//! Texts in the page's language, from Fluent files (https://projectfluent.org)
//! that a Rust app carries in its .wasm: the sandbox has no files, so the
//! app embeds them.
//!
//! ```ignore
//! const TEXTS: Catalog = &[
//!     ("de", include_str!("../locales/de.ftl")),
//!     ("en", include_str!("../locales/en.ftl")),
//! ];
//! let t = Texts::new(TEXTS, &language::current());
//! ```
//!
//! In an Askama template, `{{ t.text("hero-title") }}` is escaped like any
//! value; a message with markup goes out as it is, `{{ t.html("intro")|safe }}`,
//! its arguments escaped. Plurals and arguments are the Fluent file's:
//! `t.text_with("items", &[("n", 3.into())])`.
//!
//! Whoever writes the texts changes the .ftl files, not the Rust code; the
//! tests check that every language has every message the code uses
//! (`check`, `check_used`).

use std::cell::OnceCell;

pub use fluent_bundle::FluentValue as Value;
use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};

/// The app's texts: each language's tag and its Fluent file, the first the
/// one every other falls back to.
pub type Catalog = &'static [(&'static str, &'static str)];

/// The texts in one language.
pub struct Texts {
    lang: &'static str,
    bundle: FluentBundle<FluentResource>,
    /// The first language's, for a message the language lacks: made when
    /// one is.
    first: OnceCell<Option<FluentBundle<FluentResource>>>,
    catalog: Catalog,
}

impl Texts {
    /// The texts in `lang`, else in the catalog's first language.
    pub fn new(catalog: Catalog, lang: &str) -> Texts {
        let (tag, ftl) = catalog.iter().find(|(tag, _)| *tag == lang).or(catalog.first()).copied().unwrap_or(("en", ""));
        Texts { lang: tag, bundle: bundle(tag, ftl), first: OnceCell::new(), catalog }
    }

    /// The language the texts are in: the one asked for if the catalog has
    /// it.
    pub fn lang(&self) -> &str {
        self.lang
    }

    /// A message as text; a template escapes it.
    pub fn text(&self, id: &str) -> String {
        self.format(id, None)
    }

    /// A message with arguments, like `&[("n", 3.into())]`.
    pub fn text_with(&self, id: &str, args: &[(&str, Value)]) -> String {
        self.format(id, Some(fluent_args(args, false)))
    }

    /// A message with markup, as it is, for `|safe`.
    pub fn html(&self, id: &str) -> String {
        self.format(id, None)
    }

    /// A message with markup and arguments; the arguments are escaped.
    pub fn html_with(&self, id: &str, args: &[(&str, Value)]) -> String {
        self.format(id, Some(fluent_args(args, true)))
    }

    fn format(&self, id: &str, args: Option<FluentArgs>) -> String {
        let first = || self.first.get_or_init(|| self.catalog.first().filter(|(tag, _)| *tag != self.lang).map(|(tag, ftl)| bundle(tag, ftl))).as_ref();
        let found = self.bundle.get_message(id).map(|m| (&self.bundle, m)).or_else(|| first().and_then(|b| b.get_message(id).map(|m| (b, m))));
        let Some((bundle, pattern)) = found.and_then(|(b, m)| m.value().map(|p| (b, p))) else {
            return format!("[{id}]");
        };
        let mut errors = vec![];
        bundle.format_pattern(pattern, args.as_ref(), &mut errors).into_owned()
    }
}

fn bundle(tag: &str, ftl: &str) -> FluentBundle<FluentResource> {
    let mut bundle = FluentBundle::new(vec![tag.parse().unwrap_or_default()]);
    // Plain text around the arguments: no Unicode isolation marks in HTML.
    bundle.set_use_isolating(false);
    // A file with errors still has its other messages; `check` tells.
    let resource = FluentResource::try_new(ftl.to_string()).unwrap_or_else(|(resource, _)| resource);
    let _ = bundle.add_resource(resource);
    bundle
}

fn fluent_args<'a>(args: &[(&'a str, Value<'a>)], escaped: bool) -> FluentArgs<'a> {
    let mut out = FluentArgs::new();
    for (name, value) in args {
        match value {
            Value::String(s) if escaped => out.set(*name, escape(s)),
            other => out.set(*name, other.clone()),
        }
    }
    out
}

/// Text for HTML.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// What is wrong with a catalog: a file that doesn't parse, a message a
/// language lacks or only it has (beside the first's), a message without
/// a value. Empty when all is well; for the app's tests.
pub fn check(catalog: Catalog) -> Vec<String> {
    let mut problems = vec![];
    let Some((first, _)) = catalog.first() else { return vec!["the catalog has no language".into()] };
    let ids = |tag: &str, ftl: &str, problems: &mut Vec<String>| -> Vec<String> {
        let resource = match FluentResource::try_new(ftl.to_string()) {
            Ok(r) => r,
            Err((r, errors)) => {
                problems.extend(errors.iter().map(|e| format!("{tag}: {e}")));
                r
            }
        };
        let mut ids = vec![];
        for entry in resource.entries() {
            if let fluent_syntax::ast::Entry::Message(m) = entry {
                if m.value.is_none() {
                    problems.push(format!("{tag}: {} has no value", m.id.name));
                }
                ids.push(m.id.name.to_string());
            }
        }
        ids
    };
    let first_ids = ids(first, catalog[0].1, &mut problems);
    for (tag, ftl) in &catalog[1..] {
        let these = ids(tag, ftl, &mut problems);
        problems.extend(first_ids.iter().filter(|id| !these.contains(id)).map(|id| format!("{tag} lacks {id}")));
        problems.extend(these.iter().filter(|id| !first_ids.contains(id)).map(|id| format!("{tag} has {id}, which {first} lacks")));
    }
    problems
}

/// The messages the code and templates in `sources` use, as
/// `.text("id"`, `.text_with("id"`, `.html("id"` or `.html_with("id"`,
/// that the catalog's first language lacks; and those it has that none
/// uses. Empty when all is well; for the app's tests.
pub fn check_used(catalog: Catalog, sources: &[&str]) -> Vec<String> {
    let Some((first, ftl)) = catalog.first() else { return vec!["the catalog has no language".into()] };
    let bundle = bundle(first, ftl);
    let mut used = vec![];
    for source in sources {
        for call in [".text(\"", ".text_with(\"", ".html(\"", ".html_with(\""] {
            for (at, _) in source.match_indices(call) {
                let rest = &source[at + call.len()..];
                if let Some(end) = rest.find('"') {
                    used.push(rest[..end].to_string());
                }
            }
        }
    }
    let mut problems: Vec<String> = used.iter().filter(|id| !bundle.has_message(id)).map(|id| format!("{first} lacks {id}, which is used")).collect();
    problems.sort();
    problems.dedup();
    let resource = FluentResource::try_new(ftl.to_string()).unwrap_or_else(|(r, _)| r);
    for entry in resource.entries() {
        if let fluent_syntax::ast::Entry::Message(m) = entry
            && !used.iter().any(|id| id == m.id.name)
        {
            problems.push(format!("{} is not used", m.id.name));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOG: Catalog = &[
        (
            "de",
            "hello = Hallo { $name }\nitems = { $n ->\n    [one] ein Artikel\n   *[other] { $n } Artikel\n}\nlink = Zur <a href=\"/x\">Liste</a> von { $who }\nonly-first = Nur hier\n",
        ),
        (
            "en",
            "hello = Hello { $name }\nitems = { $n ->\n    [one] one item\n   *[other] { $n } items\n}\nlink = To the <a href=\"/x\">list</a> of { $who }\n",
        ),
    ];

    #[test]
    fn texts_in_the_asked_language_else_the_first() {
        let en = Texts::new(CATALOG, "en");
        assert_eq!(en.lang(), "en");
        assert_eq!(en.text_with("hello", &[("name", "Ann".into())]), "Hello Ann", "no isolation marks");
        assert_eq!(en.text_with("items", &[("n", 1.into())]), "one item");
        assert_eq!(en.text_with("items", &[("n", 3.into())]), "3 items");
        assert_eq!(en.text("only-first"), "Nur hier", "a message English lacks is German");
        assert_eq!(en.text("nothing"), "[nothing]");
        let fr = Texts::new(CATALOG, "fr");
        assert_eq!((fr.lang(), fr.text_with("items", &[("n", 1.into())]).as_str()), ("de", "ein Artikel"));
    }

    #[test]
    fn markup_stays_and_its_arguments_are_escaped() {
        let de = Texts::new(CATALOG, "de");
        assert_eq!(de.html_with("link", &[("who", "<b>Ann</b>".into())]), "Zur <a href=\"/x\">Liste</a> von &lt;b&gt;Ann&lt;/b&gt;");
    }

    #[test]
    fn the_checks_name_what_a_language_lacks_and_what_nobody_uses() {
        assert_eq!(check(CATALOG), ["en lacks only-first"]);
        let broken: Catalog = &[("de", "a = A\n"), ("en", "a = A\nb = = =\n")];
        assert!(!check(broken).is_empty());
        let template = r#"{{ t.text("hello") }} {{ t.html_with("link", x)|safe }} {{ t.text("gone") }}"#;
        let code = r#"t.text_with("items", &[("n", n.into())])"#;
        assert_eq!(check_used(CATALOG, &[template, code]), ["de lacks gone, which is used", "only-first is not used"]);
    }
}
