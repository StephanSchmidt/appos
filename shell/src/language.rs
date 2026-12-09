//! The page's language. A site has languages (`--languages`, the first its
//! own); the address says which one a page is asked in: /en/... for a
//! further one, nothing for the first. The middleware takes the prefix off,
//! so routes, apps and kits see the path as always, and keeps it in `Asked`
//! for the links the page shows. An app offers some of the languages
//! (app.toml's `languages`, else the site's first): asked in one it doesn't
//! offer, it answers in its first, and its links keep the prefix, so the
//! next page is in the asked language again.
//!
//! A further language may have an origin of its own
//! (`--language-origin en=https://acme.com`): there it is the only one and
//! has no prefix, and its prefix on the site's origin leads there, so a
//! page has one address per language.
//!
//! The shell's own pages for visitors (not found, not allowed, busy) are in
//! German and English here (`Texts`); the admin screen is in English.

use std::sync::Arc;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::shell::Shell;

/// How many languages a site or an app may have.
pub const MAX_LANGUAGES: usize = 16;

/// A language tag as sites and apps name them: two or three lowercase
/// letters, maybe a region, like "de", "en" or "pt-BR". It is a segment of
/// the site's paths.
pub fn validate_tag(tag: &str) -> Result<(), String> {
    let (lang, region) = match tag.split_once('-') {
        Some((lang, region)) => (lang, Some(region)),
        None => (tag, None),
    };
    let lang_ok = (2..=3).contains(&lang.len()) && lang.bytes().all(|b| b.is_ascii_lowercase());
    let region_ok = region.is_none_or(|r| r.len() == 2 && r.bytes().all(|b| b.is_ascii_uppercase()));
    if lang_ok && region_ok { Ok(()) } else { Err(format!("{tag:?}: a language tag, like \"de\", \"en\" or \"pt-BR\"")) }
}

/// Languages as a site or an app lists them: valid, each once, a few.
pub fn validate_list(tags: &[String]) -> Result<(), String> {
    if tags.len() > MAX_LANGUAGES {
        return Err(format!("{} languages: at most {MAX_LANGUAGES}", tags.len()));
    }
    for (i, tag) in tags.iter().enumerate() {
        validate_tag(tag)?;
        if tags[..i].contains(tag) {
            return Err(format!("{tag:?} is listed twice"));
        }
    }
    Ok(())
}

/// The further languages' own origins as the site lists them
/// (`--language-origin TAG=URL`): each a further language of the site,
/// once, at an http(s) origin without a path, which neither the site nor
/// another language has. Trailing slashes go.
pub fn validate_origins(site: &[String], origin: &str, own: &mut [(String, String)]) -> Result<(), String> {
    let site_host = origin_host(origin).ok_or_else(|| format!("{origin:?} is no origin, like \"https://acme.de\""))?;
    let mut hosts = vec![site_host];
    for (tag, at) in own.iter_mut() {
        *at = at.trim_end_matches('/').to_string();
        if !site.iter().skip(1).any(|t| t == tag) {
            return Err(format!("{tag:?} is none of the site's further languages ({}): the first is at the site's origin", site.join(", ")));
        }
        let uri: Option<axum::http::Uri> = at.parse().ok();
        let plain =
            uri.as_ref().is_some_and(|u| matches!(u.scheme_str(), Some("http" | "https")) && u.path() == "/" && u.query().is_none() && !at.contains('@'));
        let host = origin_host(at).filter(|_| plain).ok_or_else(|| format!("{tag}={at}: an origin, like https://acme.com, without a path"))?;
        if hosts.contains(&host) {
            return Err(format!("{tag}={at}: {host} is the site's or another language's already"));
        }
        hosts.push(host);
    }
    Ok(())
}

/// The host of an origin, as Host headers are compared with it.
pub fn origin_host(origin: &str) -> Option<String> {
    origin.parse::<axum::http::Uri>().ok()?.host().map(crate::web::plain_host)
}

/// The language a request's address asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// One of the site's languages.
    pub tag: String,
    /// Where the site's paths start in it: "" for the site's first and at
    /// a language's own origin, else like "/en".
    pub prefix: String,
    /// The path and query below the prefix, as asked.
    rest: String,
    /// The origin the page was asked at when it is its language's own
    /// (`--language-origin`); None at the site's.
    pub origin: Option<String>,
    /// Where each of the site's languages starts, when some have origins
    /// of their own: whole URLs, like "https://acme.com" or
    /// "https://acme.de/fr". Empty otherwise: then it is the prefix.
    homes: Vec<(String, String)>,
}

impl Asked {
    /// The site's first language, at `rest`.
    pub fn first(site: &[String], rest: &str) -> Asked {
        Asked { tag: site.first().cloned().unwrap_or_else(|| "en".into()), prefix: String::new(), rest: rest.into(), origin: None, homes: vec![] }
    }

    /// What a request to `host` for `path_and_query` asks for, on a site
    /// at `origin` whose further languages may have origins of their own
    /// (`own`): at one of those, its language, without a prefix; anywhere
    /// else as `of` says. Err: a language with an origin of its own, asked
    /// by its prefix: the address of the page there.
    pub fn at(site: &[String], origin: &str, own: &[(String, String)], host: &str, path_and_query: &str) -> Result<Asked, String> {
        let homes: Vec<(String, String)> = if own.is_empty() {
            vec![]
        } else {
            let origin = origin.trim_end_matches('/');
            site.iter()
                .map(|t| match own.iter().find(|(o, _)| o == t) {
                    Some((_, at)) => (t.clone(), at.clone()),
                    None => (t.clone(), format!("{origin}{}", prefix_of(site, t))),
                })
                .collect()
        };
        let host = host.parse::<axum::http::uri::Authority>().map(|a| crate::web::plain_host(a.host())).unwrap_or_default();
        if let Some((tag, at)) = own.iter().find(|(_, at)| origin_host(at).as_deref() == Some(host.as_str())) {
            return Ok(Asked { tag: tag.clone(), prefix: String::new(), rest: path_and_query.into(), origin: Some(at.clone()), homes });
        }
        let asked = Asked { homes, ..Asked::of(site, path_and_query) };
        match own.iter().find(|(t, _)| *t == asked.tag) {
            Some((_, at)) => Err(format!("{at}{}", asked.rest)),
            None => Ok(asked),
        }
    }

    /// What `path_and_query` asks for on a site with these languages: the
    /// prefix, if it names one but the first, and the rest below it.
    pub fn of(site: &[String], path_and_query: &str) -> Asked {
        let (path, query) = match path_and_query.split_once('?') {
            Some((path, query)) => (path, Some(query)),
            None => (path_and_query, None),
        };
        let segment = path.trim_start_matches('/').split('/').next().unwrap_or("");
        match site.iter().skip(1).find(|tag| tag.as_str() == segment) {
            Some(tag) => {
                let below = &path[1 + segment.len()..];
                let below = if below.is_empty() { "/" } else { below };
                let rest = match query {
                    Some(q) => format!("{below}?{q}"),
                    None => below.to_string(),
                };
                Asked { tag: tag.clone(), prefix: format!("/{tag}"), rest, origin: None, homes: vec![] }
            }
            None => Asked::first(site, path_and_query),
        }
    }

    /// `path` on the site in the asked language: the prefix and the path.
    pub fn site_path(&self, path: &str) -> String {
        prefixed(&self.prefix, path)
    }

    /// The same, asked for the site's `path` instead: the home app's own
    /// root is the site's home.
    pub fn at_path(&self, path: &str) -> Asked {
        Asked { rest: path.into(), ..self.clone() }
    }

    /// Where `tag` starts: its home when some languages have origins of
    /// their own, else its prefix.
    fn home(&self, site: &[String], tag: &str) -> String {
        match self.homes.iter().find(|(t, _)| t == tag) {
            Some((_, home)) => home.clone(),
            None => prefix_of(site, tag),
        }
    }

    /// The language of a page of an app that offers `offered` (app.toml's
    /// languages; none: the site's first): the asked one if it is offered,
    /// else the app's first. Its links keep the asked prefix.
    pub fn page(&self, site: &[String], offered: &[String]) -> Language {
        let offered: Vec<String> = if offered.is_empty() { site.iter().take(1).cloned().collect() } else { offered.to_vec() };
        let tag = if offered.contains(&self.tag) { self.tag.clone() } else { offered.first().cloned().unwrap_or_else(|| self.tag.clone()) };
        // Without the query: it may hold what the page must not show, like
        // a code.
        let path = self.rest.split('?').next().unwrap_or("/");
        let alternates = site.iter().map(|t| (t.clone(), prefixed(&self.home(site, t), path))).collect();
        let offered = offered.into_iter().filter(|t| site.contains(t)).collect();
        Language { tag, prefix: self.prefix.clone(), alternates, offered, origin: self.origin.clone() }
    }

    /// The language of one of the shell's own pages: any of the site's.
    pub fn shell_page(&self, site: &[String]) -> Language {
        self.page(site, site)
    }
}

/// Where the site's paths start in `tag`.
fn prefix_of(site: &[String], tag: &str) -> String {
    if site.first().is_some_and(|first| first == tag) { String::new() } else { format!("/{tag}") }
}

/// `path` (with its query) below `prefix`: /en/ for the site's root.
fn prefixed(prefix: &str, path: &str) -> String {
    if prefix.is_empty() {
        path.to_string()
    } else if path.is_empty() {
        format!("{prefix}/")
    } else {
        format!("{prefix}{path}")
    }
}

/// A page's language, for the page and its frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// The page's: a language tag.
    pub tag: String,
    /// Where the site's paths start in the language the address asked
    /// for: "" or like "/en". Links to other pages get it.
    pub prefix: String,
    /// The page in each of the site's languages, for a switch: the tag and
    /// where, without the query; whole URLs when some languages have
    /// origins of their own. In one its app doesn't offer, the page is in
    /// the app's first.
    pub alternates: Vec<(String, String)>,
    /// The site's languages its app offers.
    pub offered: Vec<String>,
    /// The origin the page was asked at when it is its language's own; None
    /// at the site's.
    pub origin: Option<String>,
}

impl Language {
    /// `href`, a path on the site, in the asked language.
    pub fn link(&self, href: &str) -> String {
        if href.starts_with('/') { prefixed(&self.prefix, href) } else { href.to_string() }
    }

    /// The page's one address for search engines: where it is in the
    /// language it is in, without the query. A path when the site's
    /// languages share its origin.
    pub fn canonical(&self) -> Option<&str> {
        self.alternates.iter().find(|(tag, _)| *tag == self.tag).map(|(_, href)| href.as_str())
    }

    /// The page in the languages its app offers, for search engines: none
    /// for a page in one.
    pub fn translations(&self) -> Vec<&(String, String)> {
        let them: Vec<_> = self.alternates.iter().filter(|(tag, _)| self.offered.contains(tag)).collect();
        if them.len() < 2 { vec![] } else { them }
    }

    /// The shell's own texts in this language.
    pub fn texts(&self) -> Texts {
        Texts::of(&self.tag)
    }
}

/// The middleware: takes the language's prefix off the path and puts what
/// was asked into the request's extensions. The prefix of a language with
/// an origin of its own leads there, a 308.
pub async fn strip(State(shell): State<Arc<Shell>>, mut req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).or_else(|| req.uri().authority().map(|a| a.as_str())).unwrap_or("");
    let path = req.uri().path_and_query().map_or("/", |p| p.as_str());
    let asked = match Asked::at(&shell.languages, &shell.origin, &shell.language_origins, host, path) {
        Ok(asked) => asked,
        Err(there) => {
            return match HeaderValue::from_str(&there) {
                Ok(to) => (StatusCode::PERMANENT_REDIRECT, [(header::LOCATION, to)]).into_response(),
                Err(_) => StatusCode::BAD_REQUEST.into_response(),
            };
        }
    };
    if !asked.prefix.is_empty() {
        let mut parts = req.uri().clone().into_parts();
        if let Ok(rest) = asked.rest.parse() {
            parts.path_and_query = Some(rest);
        }
        if let Ok(uri) = axum::http::Uri::from_parts(parts) {
            *req.uri_mut() = uri;
        }
    }
    req.extensions_mut().insert(asked);
    next.run(req).await
}

impl<S: Send + Sync> FromRequestParts<S> for Asked {
    type Rejection = std::convert::Infallible;

    /// Without the middleware (the platform's listener): English, the
    /// admin screen's.
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(parts.extensions.get::<Asked>().cloned().unwrap_or_else(|| Asked::first(&["en".into()], parts.uri.path())))
    }
}

/// The shell's texts for visitors, in German or English; English for any
/// other language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texts {
    De,
    En,
}

impl Texts {
    pub fn of(tag: &str) -> Texts {
        if tag == "de" || tag.starts_with("de-") { Texts::De } else { Texts::En }
    }

    fn pick(self, de: &'static str, en: &'static str) -> &'static str {
        match self {
            Texts::De => de,
            Texts::En => en,
        }
    }

    pub fn not_found(self) -> &'static str {
        self.pick("Nicht gefunden", "Not found")
    }

    pub fn no_such_page(self) -> &'static str {
        self.pick("Diese Seite gibt es nicht.", "No such page.")
    }

    pub fn no_app_here(self) -> &'static str {
        self.pick("Hier wohnt keine App.", "No app lives here.")
    }

    pub fn app_has_no_such_page(self) -> &'static str {
        self.pick("Diese Seite hat die App nicht.", "This app has no such page.")
    }

    pub fn not_allowed(self) -> &'static str {
        self.pick("Nicht erlaubt", "Not allowed")
    }

    pub fn cant_here(self) -> &'static str {
        self.pick("Das darfst du hier nicht.", "You can't do this here.")
    }

    pub fn cant_in(self, app: &str, owner: Option<&str>) -> String {
        match (self, owner) {
            (Texts::De, Some(owner)) => format!("Das darfst du in {app} nicht. Wenn du es solltest, frag {owner}, wem die App gehört."),
            (Texts::De, None) => format!("Das darfst du in {app} nicht."),
            (Texts::En, Some(owner)) => format!("You can't do this in {app}. If you should, ask its owner, {owner}."),
            (Texts::En, None) => format!("You can't do this in {app}."),
        }
    }

    pub fn turned_off(self) -> &'static str {
        self.pick("Abgeschaltet", "Turned off")
    }

    pub fn is_turned_off(self, app: &str) -> String {
        match self {
            Texts::De => format!("{app} ist gerade abgeschaltet. Versuch es später noch einmal."),
            Texts::En => format!("{app} is turned off for now. Try again later."),
        }
    }

    pub fn waiting(self) -> &'static str {
        self.pick("Wartet", "Waiting")
    }

    pub fn waits_for(self, app: &str, kit: &str) -> String {
        match self {
            Texts::De => format!("{app} wartet auf {kit}, das es braucht. Versuch es später noch einmal."),
            Texts::En => format!("{app} waits for {kit}, which it uses. Try again later."),
        }
    }

    pub fn busy(self) -> &'static str {
        self.pick("Ausgelastet", "Busy")
    }

    pub fn app_is_busy(self) -> &'static str {
        self.pick("Diese App ist gerade ausgelastet. Versuch es gleich noch einmal.", "This app is busy. Try again in a moment.")
    }

    pub fn unavailable(self) -> &'static str {
        self.pick("Nicht erreichbar", "Unavailable")
    }

    pub fn app_is_unavailable(self) -> &'static str {
        self.pick("Diese App ist gerade nicht erreichbar. Der Rest der Seite geht.", "This app is unavailable right now. The rest of the site works.")
    }

    pub fn app_error(self) -> &'static str {
        self.pick("Fehler in der App", "App error")
    }

    pub fn sign_in(self) -> &'static str {
        self.pick("Anmelden", "Sign in")
    }

    pub fn not_signed_in(self) -> &'static str {
        self.pick("Nicht angemeldet", "Not signed in")
    }

    pub fn sign_in_unavailable(self) -> &'static str {
        self.pick("Anmeldung nicht erreichbar", "Sign-in unavailable")
    }

    pub fn no_sign_in(self) -> &'static str {
        self.pick("Diese Seite hat keine Anmeldung.", "This site has no sign-in.")
    }

    pub fn sign_out(self) -> &'static str {
        self.pick("Abmelden", "Sign out")
    }

    pub fn apps(self) -> &'static str {
        "Apps"
    }

    pub fn no_apps_yet(self) -> &'static str {
        self.pick("Noch keine Apps.", "No apps yet.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> Vec<String> {
        vec!["de".into(), "en".into()]
    }

    #[test]
    fn tags_are_short_and_lowercase_with_maybe_a_region() {
        for ok in ["de", "en", "pt-BR", "gsw"] {
            assert_eq!(validate_tag(ok), Ok(()), "{ok}");
        }
        for bad in ["", "e", "EN", "en-us", "en_US", "deutsch", "../", "en/x", "de-DEU"] {
            assert!(validate_tag(bad).is_err(), "{bad}");
        }
        assert!(validate_list(&["de".into(), "de".into()]).unwrap_err().contains("twice"));
        assert!(validate_list(&vec!["de".to_string(); MAX_LANGUAGES + 1]).is_err());
    }

    #[test]
    fn the_prefix_names_a_further_language_and_the_first_has_none() {
        let site = site();
        let asked = Asked::of(&site, "/en/planen/list?x=1");
        assert_eq!((asked.tag.as_str(), asked.prefix.as_str(), asked.rest.as_str()), ("en", "/en", "/planen/list?x=1"));
        assert_eq!(asked.site_path("/planen/list"), "/en/planen/list");
        for (root, rest) in [("/en", "/"), ("/en/", "/"), ("/en?x=1", "/?x=1")] {
            assert_eq!(Asked::of(&site, root).rest, rest, "{root}");
        }
        // The first language has no prefix; a segment that only begins
        // like a language is a path.
        for (path, rest) in [("/de/planen", "/de/planen"), ("/planen", "/planen"), ("/english", "/english"), ("/", "/")] {
            let asked = Asked::of(&site, path);
            assert_eq!((asked.tag.as_str(), asked.prefix.as_str(), asked.rest.as_str()), ("de", "", rest), "{path}");
        }
    }

    #[test]
    fn a_page_is_in_the_asked_language_if_its_app_offers_it_and_keeps_the_prefix() {
        let site = site();
        let asked = Asked::of(&site, "/en/start/impressum");
        let both = asked.page(&site, &site);
        assert_eq!(both.tag, "en");
        let alternates: Vec<(String, String)> = vec![("de".into(), "/start/impressum".into()), ("en".into(), "/en/start/impressum".into())];
        assert_eq!(both.alternates, alternates);
        assert_eq!(both.translations().len(), 2);
        assert_eq!(both.link("/registrieren"), "/en/registrieren");
        assert_eq!(both.link("https://example.com/x"), "https://example.com/x");

        let german = asked.page(&site, &["de".into()]);
        assert_eq!((german.tag.as_str(), german.prefix.as_str()), ("de", "/en"), "its links stay in English");
        assert_eq!(german.alternates, alternates, "the switch shows both");
        assert!(german.translations().is_empty(), "but search engines see one language");
        assert_eq!(asked.page(&site, &[]), german, "no languages: the site's first");

        let root = Asked::of(&site, "/").page(&site, &site);
        assert_eq!(root.alternates, vec![("de".into(), "/".into()), ("en".into(), "/en/".into())]);
        let code = Asked::of(&site, "/app/verbinden?code=secret").page(&site, &site);
        assert_eq!(code.alternates, vec![("de".into(), "/app/verbinden".into()), ("en".into(), "/en/app/verbinden".into())], "no query");
    }

    #[test]
    fn a_language_at_an_origin_of_its_own_has_no_prefix_there_and_its_prefix_leads_there() {
        let site = site();
        let own = vec![("en".to_string(), "https://acme.com".to_string())];
        let at = |host: &str, path: &str| Asked::at(&site, "https://acme.de", &own, host, path);

        for host in ["acme.com", "ACME.com.", "acme.com:443"] {
            let asked = at(host, "/planen/list?x=1").unwrap();
            assert_eq!((asked.tag.as_str(), asked.prefix.as_str(), asked.origin.as_deref()), ("en", "", Some("https://acme.com")), "{host}");
            assert_eq!(asked.site_path("/planen/list"), "/planen/list");
        }
        let english = at("acme.com", "/planen/list?x=1").unwrap().page(&site, &site);
        let alternates: Vec<(String, String)> = vec![("de".into(), "https://acme.de/planen/list".into()), ("en".into(), "https://acme.com/planen/list".into())];
        assert_eq!(english.alternates, alternates);
        assert_eq!(english.canonical(), Some("https://acme.com/planen/list"));
        assert_eq!(english.link("/registrieren"), "/registrieren");
        assert_eq!(at("acme.com", "/en/planen").unwrap().rest, "/en/planen", "a path there like any");

        let german = at("acme.de", "/planen/list").unwrap();
        assert_eq!((german.tag.as_str(), german.prefix.as_str(), german.origin.as_deref()), ("de", "", None));
        assert_eq!(german.page(&site, &site).alternates, alternates, "whole URLs on the site's origin too");
        assert_eq!(german.page(&site, &site).canonical(), Some("https://acme.de/planen/list"));
        let only_german = at("acme.com", "/x").unwrap().page(&site, &["de".into()]);
        assert_eq!(only_german.canonical(), Some("https://acme.de/x"), "the page is in German");

        assert_eq!(at("acme.de", "/en/planen?x=1"), Err("https://acme.com/planen?x=1".into()));
        assert_eq!(at("anything", "/en"), Err("https://acme.com/".into()));
        let root = at("acme.de", "/").unwrap().page(&site, &site);
        assert_eq!(root.alternates, vec![("de".into(), "https://acme.de/".into()), ("en".into(), "https://acme.com/".into())]);

        // Without origins of their own, as the prefix says.
        let plain = Asked::at(&site, "https://acme.de", &[], "acme.de", "/en/planen").unwrap();
        assert_eq!(plain.page(&site, &site).alternates, vec![("de".into(), "/planen".into()), ("en".into(), "/en/planen".into())]);
        assert_eq!(plain.page(&site, &site).canonical(), Some("/en/planen"));
    }

    #[test]
    fn a_language_origin_is_a_further_languages_own() {
        let site = site();
        let check = |tag: &str, at: &str| {
            let mut own = vec![(tag.to_string(), at.to_string())];
            validate_origins(&site, "https://acme.de", &mut own).map(|_| own[0].1.clone())
        };
        assert_eq!(check("en", "https://acme.com/"), Ok("https://acme.com".into()));
        assert_eq!(check("en", "http://en.localhost:8080"), Ok("http://en.localhost:8080".into()));
        for (tag, at) in [
            ("de", "https://acme.com"),
            ("fr", "https://acme.fr"),
            ("en", "https://acme.com/en"),
            ("en", "acme.com"),
            ("en", "ftp://acme.com"),
            ("en", "https://ACME.de"),
        ] {
            assert!(check(tag, at).is_err(), "{tag}={at}");
        }
        let mut twice = vec![("en".to_string(), "https://acme.com".to_string()), ("en".to_string(), "https://acme.com".to_string())];
        assert!(validate_origins(&site, "https://acme.de", &mut twice).is_err());
    }

    #[test]
    fn the_shells_texts_are_german_or_english() {
        assert_eq!(Texts::of("de").not_found(), "Nicht gefunden");
        assert_eq!(Texts::of("de-AT").sign_in(), "Anmelden");
        assert_eq!(Texts::of("fr").not_found(), "Not found");
        assert!(Texts::De.cant_in("Planen", Some("Anna")).contains("frag Anna"));
    }
}
