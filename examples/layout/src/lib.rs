//! The site's frame, as an app: the header above every page (the brand, the
//! apps' menu, sign in or out) and the footer below it (the apps' "footer"
//! links). It looks like the shell's own frame, the one the site has while
//! no app frames it. Copy this app and change templates/ to give the site
//! its own look; `appos guide layout` explains how a layout works.
//!
//! The shell starts the handler "layout" for every full page of the site,
//! htmx updates not. It sets "header" and "footer" and may add to <head>;
//! the page goes between them. If it fails, the page shows in the shell's
//! frame, so a broken layout doesn't take the site down.
//!
//! It holds the grant layout and nothing else. To show who is signed in,
//! add the grant user-read and call `users::current()`.

mod appos;
mod frame;

use appos::{App, Request, page, registry};

/// The handler the shell starts to frame a page.
const LAYOUT: &str = "layout";

struct Layout;

impl App for Layout {
    fn init() {
        registry::set_layout(LAYOUT);
    }

    fn start(handler: String, req: Request) {
        if handler == LAYOUT {
            frame::show();
        } else {
            appos::dispatch(&[], &handler, &req);
        }
        page::done();
    }
}

appos::export!(Layout with_types_in appos);
