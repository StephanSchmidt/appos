//! The site's frame, by an app. One app may frame every page
//! (registry::set-layout, with the grant layout). web.rs builds each full
//! page in the shell's own frame as always; when a layout app is live,
//! `apply` then starts its layout handler with the page (frame::current)
//! and puts the page between the "header" and "footer" the handler sets.
//!
//! The shell's frame stays the fallback: when the layout fails, is busy,
//! is turned off or answers with something other than a header and a
//! footer, the page goes out in the shell's frame. A layout can't take the
//! site down. A failure counts toward the layout's rollback like any
//! request's. The admin screen keeps the shell's frame always.

use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::auth::Who;
use crate::platform::{Outcome, Usage, now_ms};
use crate::runtime::{self, LoadedApp, QUEUE_WAIT, frame};
use crate::shell::Shell;
use crate::terminal_errorln as eprintln;

/// A full page web.rs built, for the layout to frame: on the response,
/// only while the site has a layout.
#[derive(Clone)]
pub struct Framing {
    pub who: Who,
    /// The page's language.
    pub lang: crate::language::Language,
    /// The page's place on the site for the menu ("" for the shell's
    /// messages), its language's prefix first, as the shell's frame has
    /// it.
    pub current: String,
    pub title: String,
    /// What the app added to <head>.
    pub head: Vec<String>,
    /// The page itself, without a frame.
    pub main: String,
    /// The app whose page it is.
    pub app: Option<String>,
}

/// The middleware: a full page goes out in the layout's frame if the site
/// has a layout that answers, otherwise as it is.
pub async fn apply(State(shell): State<Arc<Shell>>, req: Request, next: Next) -> Response {
    let head_only = req.method() == Method::HEAD;
    let path = match req.extensions().get::<crate::language::Asked>() {
        Some(asked) => asked.site_path(req.uri().path()),
        None => req.uri().path().to_string(),
    };
    let mut resp = next.run(req).await;
    let Some(framing) = resp.extensions_mut().remove::<Framing>() else { return resp };
    if head_only {
        return resp;
    }
    let Some(app) = shell.state.layout() else { return resp };
    if let Some(html) = framed(&shell, &app, &framing, &path).await {
        resp.headers_mut().remove(header::CONTENT_LENGTH);
        *resp.body_mut() = Body::from(html);
    }
    resp
}

/// The page in the layout's frame; none if the layout didn't frame it.
async fn framed(shell: &Arc<Shell>, app: &LoadedApp, page: &Framing, path: &str) -> Option<String> {
    let handler = app.layout.as_deref()?;
    let app_id = &app.manifest.app.id;
    let mut usage = Usage {
        at: now_ms(),
        app_id: app_id.clone(),
        label: app.label.clone(),
        route: "layout".into(),
        outcome: Outcome::Busy,
        status: 503,
        wall_us: 0,
        queue_us: 0,
        fuel: 0,
        io: 0,
        runs: 0,
        error: None,
        risk: shell.risk.of_app(&app.manifest),
    };
    let queued = Instant::now();
    let Ok(Ok(permit)) = tokio::time::timeout(QUEUE_WAIT, app.concurrency.clone().acquire_owned()).await else {
        usage.queue_us = queued.elapsed().as_micros() as u64;
        shell.usage.record(usage);
        return None;
    };
    usage.queue_us = queued.elapsed().as_micros() as u64;
    if let Some(kit) = shell.live().waits(app) {
        drop(permit);
        usage.error = Some(format!("{kit} doesn't serve"));
        shell.usage.record(usage);
        return None;
    }
    let request = runtime::Request {
        method: "GET".into(),
        path: path.to_string(),
        params: vec![],
        query: vec![],
        form: vec![],
        base: format!("{}/{app_id}", page.lang.prefix),
        origin: shell.origin.clone(),
        htmx: false,
        now: chrono::Local::now().to_rfc3339(),
    };
    let access = crate::access::of_layout(shell, &page.who, app);
    let user = crate::access::user(shell, &page.who);
    let started = Instant::now();
    let (result, cost) =
        runtime::call(app, handler, &request, shell.state.budget(app), access, user, shell.live(), Some(current(shell, page, path)), page.lang.clone()).await;
    drop(permit);
    if cost.sent > 0 {
        shell.outbox.wake();
    }
    usage.wall_us = started.elapsed().as_micros() as u64;
    (usage.fuel, usage.io, usage.runs) = (cost.fuel, cost.io, cost.runs);
    let html = match result {
        Ok(answer) => match wrap(shell, page, answer) {
            Ok(html) => {
                (usage.outcome, usage.status) = (Outcome::Ok, 200);
                Some(html)
            }
            Err(why) => {
                eprintln!("[{app_id}] layout: {why}");
                (usage.outcome, usage.status) = (Outcome::ServerError, 500);
                usage.error = Some(why);
                None
            }
        },
        Err(f) => {
            let cause = f.error.root_cause().to_string();
            eprintln!("[{app_id}] layout failed ({}): {cause}", f.kind);
            usage.outcome = f.kind;
            usage.status = if f.kind == Outcome::Denied { 403 } else { 503 };
            usage.error = Some(std::iter::once(cause).chain(f.output).collect::<Vec<_>>().join("\n"));
            if f.kind.counts_toward_rollback() {
                match &f.kit {
                    Some((kit, label)) => crate::deploy::note_failure(shell, kit, label),
                    None => crate::deploy::note_failure(shell, app_id, &app.label),
                }
            }
            None
        }
    };
    shell.usage.record(usage);
    html
}

/// What frame::current tells the layout.
fn current(shell: &Shell, page: &Framing, path: &str) -> frame::Framed {
    let regions = crate::web::regions(shell, &page.lang)
        .into_iter()
        .map(|(name, links)| {
            let active = crate::web::active(&links, &page.current).cloned();
            let links = links.into_iter().map(|(label, href)| frame::Link { active: active.as_ref() == Some(&href), label, href }).collect();
            frame::Region { name, links }
        })
        .collect();
    let (sign_in, sign_out) = match (&shell.auth, page.who.identity()) {
        (None, _) => (None, None),
        (Some(_), Some(_)) => (None, Some(crate::web::SIGN_OUT.to_string())),
        (Some(_), None) => (Some(page.lang.link(&crate::web::sign_in(&page.current))), None),
    };
    let title = page.head.iter().find_map(|h| title_in(h)).map_or_else(|| page.title.clone(), |(_, text)| unescape(text));
    frame::Framed { path: path.to_string(), title, app: page.app.clone(), regions, sign_in, sign_out }
}

/// The first <title> in `head`: where it is, and its text as HTML.
fn title_in(head: &str) -> Option<(std::ops::Range<usize>, &str)> {
    let start = head.find("<title")?;
    let text = start + head[start..].find('>')? + 1;
    let end = text + head[text..].find("</title>")?;
    Some((start..end + "</title>".len(), &head[text..end]))
}

/// Text from HTML as escape() writes it.
fn unescape(html: &str) -> String {
    html.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// The page between the layout's header and footer, its head after the
/// layout's. A <title> of the layout's names the tab instead of the
/// page's.
fn wrap(shell: &Shell, page: &Framing, answer: runtime::Page) -> Result<String, String> {
    if answer.redirect.is_some() || answer.status != 200 {
        return Err(format!("a layout sets HTML only, not status {} or a redirect", answer.status));
    }
    let (mut header, mut footer) = (None, None);
    for (name, html) in answer.html {
        match name.as_str() {
            "header" => header = Some(html),
            "footer" => footer = Some(html),
            other => return Err(format!("set-html {other:?}: a layout sets \"header\" and \"footer\"")),
        }
    }
    let (Some(header), Some(footer)) = (header, footer) else {
        return Err("a layout sets both \"header\" and \"footer\" (one may be empty)".into());
    };
    let titled = answer.head.iter().any(|h| title_in(h).is_some());
    let without_title = |h: &String| match title_in(h) {
        Some((at, _)) if titled => format!("{}{}", &h[..at.start], &h[at.end..]),
        _ => h.clone(),
    };
    let head: Vec<String> = answer.head.into_iter().chain(page.head.iter().map(without_title)).filter(|h| !h.is_empty()).collect();
    let body = format!("{header}\n<main>{}</main>\n{footer}", page.main);
    Ok(crate::web::document(shell, &page.lang, &page.current, &page.title, &head, &body))
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    use super::*;
    use crate::bundle::Bundle;
    use crate::platform::Actor;
    use crate::testing::{SET_LAYOUT, layout_bundle};

    async fn deploy(shell: &Arc<Shell>, bundle: Bundle) -> anyhow::Result<()> {
        crate::deploy::deploy(shell, &bundle.pack().unwrap(), Actor::Cli).await.map(|_| ())
    }

    /// A shell with the test app (GET /test: "ok") and `apps`.
    async fn site(apps: Vec<Bundle>) -> (tempfile::TempDir, Arc<Shell>) {
        let dir = tempfile::tempdir().unwrap();
        let shell = crate::testing::shell(dir.path().to_path_buf());
        deploy(&shell, crate::testing::bundle("1", None)).await.unwrap();
        for app in apps {
            deploy(&shell, app).await.unwrap();
        }
        (dir, shell)
    }

    async fn get(shell: &Arc<Shell>, method: &str, uri: &str, headers: &[(&str, &str)]) -> (StatusCode, String) {
        let mut req = axum::http::Request::builder().method(method).uri(uri).header(header::HOST, "localhost");
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let resp = crate::web::router(shell.clone()).oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
        let status = resp.status();
        (status, String::from_utf8(to_bytes(resp.into_body(), 1 << 20).await.unwrap().to_vec()).unwrap())
    }

    #[tokio::test]
    async fn the_layout_frames_every_full_page() {
        let (_dir, shell) = site(vec![layout_bundle("site", "'layout'", SET_LAYOUT, true)]).await;
        // The test layout's header is the page's path, its footer the title.
        let (status, html) = get(&shell, "GET", "/test", &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains("<body>\n/test\n<main>ok</main>\nTest\n</body>"), "{html}");
        assert!(html.contains("<title>Test</title>") && html.contains("<style>l</style>"), "{html}");
        assert!(!html.contains("appos-topbar"), "{html}");
        let (_, html) = get(&shell, "GET", "/site/about", &[]).await;
        assert!(html.contains("<body>\n/site/about\n<main>about</main>\nSite\n</body>"), "{html}");
        // The shell's own pages too: the list of apps, a 404.
        let (_, html) = get(&shell, "GET", "/", &[]).await;
        assert!(html.contains("<body>\n/\n<main><div class=\"appos-page\"><h1>Apps</h1>") && html.contains("\nApps\n</body>"), "{html}");
        let (status, html) = get(&shell, "GET", "/nowhere", &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(html.contains("<body>\n/nowhere\n<main>"), "{html}");
        // An htmx update has no frame.
        let (_, html) = get(&shell, "GET", "/test", &[("hx-request", "true")]).await;
        assert!(!html.contains("<main>") && !html.contains("<body>"), "{html}");
    }

    #[tokio::test]
    async fn the_shells_frame_is_there_when_the_layout_is_not() {
        let framed_by_the_shell = |html: &str| html.contains("appos-topbar") && html.contains("<main>ok</main>");
        // No layout: the shell's frame, with the apps' footer links.
        let (_dir, shell) = site(vec![layout_bundle("site", "", "", false)]).await;
        let (_, html) = get(&shell, "GET", "/test", &[]).await;
        assert!(framed_by_the_shell(&html), "{html}");
        assert!(html.contains(r#"<footer class="appos-footer"><nav><a href="/site/about">Impressum</a></nav></footer>"#), "{html}");
        // A layout that sets the page instead of a header and a footer.
        let (_dir, shell) = site(vec![layout_bundle("site", "'layout'", "i32.const 9 i32.const 5 call $layout\n", true)]).await;
        let (status, html) = get(&shell, "GET", "/test", &[]).await;
        assert_eq!(status, StatusCode::OK);
        assert!(framed_by_the_shell(&html), "{html}");
        // A layout turned off.
        let (_dir, shell) = site(vec![layout_bundle("site", "'layout'", SET_LAYOUT, true)]).await;
        assert!(!get(&shell, "GET", "/test", &[]).await.1.contains("appos-topbar"));
        shell.state.turn("site", false, Actor::Cli, None, None).await.unwrap();
        assert!(framed_by_the_shell(&get(&shell, "GET", "/test", &[]).await.1));
    }

    #[tokio::test]
    async fn one_app_frames_the_site_and_holds_the_grant_for_it() {
        let (_dir, shell) = site(vec![]).await;
        let err = deploy(&shell, layout_bundle("site", "", SET_LAYOUT, false)).await.unwrap_err();
        assert!(format!("{err:#}").contains("registry::set-layout needs the grant layout"), "{err:#}");
        let err = deploy(&shell, layout_bundle("site", "", SET_LAYOUT, true)).await.unwrap_err();
        assert!(format!("{err:#}").contains("uses frame::current, which needs layout"), "{err:#}");
        let err = deploy(&shell, layout_bundle("site", "'layout'", "", false)).await.unwrap_err();
        assert!(format!("{err:#}").contains("holds the grant layout, but init called no registry::set-layout"), "{err:#}");
        deploy(&shell, layout_bundle("site", "'layout'", SET_LAYOUT, true)).await.unwrap();
        let err = deploy(&shell, layout_bundle("other", "'layout'", SET_LAYOUT, true)).await.unwrap_err();
        assert!(format!("{err:#}").contains("site frames the site already"), "{err:#}");
    }

    #[tokio::test]
    async fn the_layout_is_told_the_links_and_where_to_sign_in() {
        let dir = tempfile::tempdir().unwrap();
        let auth = crate::auth::Auth::parse_with("provider = \"dev\"", "http://localhost", [7; 32], "127.0.0.1:8080", &|_| None).unwrap();
        let parts = crate::testing::parts(dir.path().join("data"), Default::default());
        let shell = Shell::new(crate::shell::Parts { auth: Some(auth), ..parts }).unwrap();
        deploy(&shell, layout_bundle("site", "'layout'", SET_LAYOUT, true)).await.unwrap();
        let page = Framing {
            who: Who::default(),
            lang: crate::testing::english(),
            current: "/site/about".into(),
            title: "Site".into(),
            head: vec![],
            main: String::new(),
            app: Some("site".into()),
        };
        let framed = current(&shell, &page, "/site/about");
        let regions: Vec<_> = framed
            .regions
            .iter()
            .map(|r| (r.name.as_str(), r.links.iter().map(|l| (l.label.as_str(), l.href.as_str(), l.active)).collect::<Vec<_>>()))
            .collect();
        assert_eq!(regions, [("footer", vec![("Impressum", "/site/about", true)]), ("nav", vec![])]);
        assert_eq!((framed.sign_in.as_deref(), framed.sign_out.as_deref()), (Some("/_auth/sign-in?to=%2Fsite%2Fabout"), None));
        assert_eq!((framed.path.as_str(), framed.title.as_str(), framed.app.as_deref()), ("/site/about", "Site", Some("site")));
        // The title the page set, as text.
        let titled = Framing { head: vec!["<style>p{}</style>".into(), "<title>Tom &amp; Jerry&#39;s</title>".into()], ..page };
        assert_eq!(current(&shell, &titled, "/site/about").title, "Tom & Jerry's");
    }

    #[tokio::test]
    async fn a_title_of_the_layouts_names_the_tab_instead_of_the_pages() {
        let dir = tempfile::tempdir().unwrap();
        let shell = crate::testing::shell(dir.path().to_path_buf());
        let page = Framing {
            lang: crate::testing::english(),
            who: Who::default(),
            current: "/test".into(),
            title: "Test".into(),
            head: vec!["<title>Mine</title><style>p{}</style>".into()],
            main: "ok".into(),
            app: Some("test".into()),
        };
        let answer = |head: &[&str]| runtime::Page {
            status: 200,
            redirect: None,
            head: head.iter().map(|h| h.to_string()).collect(),
            html: vec![("header".into(), "H".into()), ("footer".into(), "F".into())],
        };
        let html = wrap(&shell, &page, answer(&["<title>Mine · Site</title>"])).unwrap();
        assert!(html.contains("<title>Mine · Site</title>\n<style>p{}</style>") && !html.contains("<title>Mine</title>"), "{html}");
        let html = wrap(&shell, &page, answer(&["<style>l{}</style>"])).unwrap();
        assert!(html.contains("<style>l{}</style>\n<title>Mine</title><style>p{}</style>"), "{html}");
        assert!(html.contains("<body>\nH\n<main>ok</main>\nF\n</body>"), "{html}");
    }
}
