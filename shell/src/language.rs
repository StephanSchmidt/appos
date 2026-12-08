//! The page's language. A site has languages (`--languages`, the first its
//! own); the address says which one a page is asked in: /en/... for a
//! further one, nothing for the first. The middleware takes the prefix off,
//! so routes, apps and kits see the path as always, and keeps it in `Asked`
//! for the links the page shows. An app offers some of the languages
//! (app.toml's `languages`, else the site's first): asked in one it doesn't
//! offer, it answers in its first, and its links keep the prefix, so the
//! next page is in the asked language again.
//!
//! The shell's own pages for visitors (not found, not allowed, busy) are in
//! German and English here (`Texts`); the admin screen is in English.

use std::sync::Arc;

use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;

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

/// The language a request's address asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// One of the site's languages.
    pub tag: String,
    /// Where the site's paths start in it: "" for the site's first, else
    /// like "/en".
    pub prefix: String,
    /// The path and query below the prefix, as asked.
    rest: String,
}

impl Asked {
    /// The site's first language, at `rest`.
    pub fn first(site: &[String], rest: &str) -> Asked {
        Asked { tag: site.first().cloned().unwrap_or_else(|| "en".into()), prefix: String::new(), rest: rest.into() }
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
                Asked { tag: tag.clone(), prefix: format!("/{tag}"), rest }
            }
            None => Asked::first(site, path_and_query),
        }
    }

    /// `path` on the site in the asked language: the prefix and the path.
    pub fn site_path(&self, path: &str) -> String {
        prefixed(&self.prefix, path)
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
        let alternates = site.iter().map(|t| (t.clone(), prefixed(&prefix_of(site, t), path))).collect();
        let offered = offered.into_iter().filter(|t| site.contains(t)).collect();
        Language { tag, prefix: self.prefix.clone(), alternates, offered }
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
    /// where, without the query. In one its app doesn't offer, the page is
    /// in the app's first.
    pub alternates: Vec<(String, String)>,
    /// The site's languages its app offers.
    pub offered: Vec<String>,
}

impl Language {
    /// `href`, a path on the site, in the asked language.
    pub fn link(&self, href: &str) -> String {
        if href.starts_with('/') { prefixed(&self.prefix, href) } else { href.to_string() }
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
/// was asked into the request's extensions.
pub async fn strip(State(shell): State<Arc<Shell>>, mut req: Request, next: Next) -> Response {
    let asked = Asked::of(&shell.languages, req.uri().path_and_query().map_or("/", |p| p.as_str()));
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
    fn the_shells_texts_are_german_or_english() {
        assert_eq!(Texts::of("de").not_found(), "Nicht gefunden");
        assert_eq!(Texts::of("de-AT").sign_in(), "Anmelden");
        assert_eq!(Texts::of("fr").not_found(), "Not found");
        assert!(Texts::De.cant_in("Planen", Some("Anna")).contains("frag Anna"));
    }
}
