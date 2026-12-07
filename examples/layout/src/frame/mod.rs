//! The frame: the page the shell tells about (`frame::current()`) turned
//! into the header and the footer.

mod domain;

use askama::Template;

use crate::appos::{self, frame, html, page};
use domain::Frame;

/// Above the page.
#[derive(Template)]
#[template(path = "frame/header.html")]
struct Header<'a> {
    frame: &'a Frame,
}

/// Below the page.
#[derive(Template)]
#[template(path = "frame/footer.html")]
struct Footer<'a> {
    frame: &'a Frame,
}

/// Sets the page's header and footer, and the frame's style.
pub fn show() {
    let frame = Frame::of(frame::current());
    appos::style(include_str!("../../templates/style.css"));
    page::set_html("header", &html(&Header { frame: &frame }));
    page::set_html("footer", &html(&Footer { frame: &frame }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appos::frame::Link;

    fn link(label: &str, href: &str, active: bool) -> Link {
        Link {
            label: label.into(),
            href: href.into(),
            active,
        }
    }

    fn frame() -> Frame {
        Frame {
            nav: vec![
                link("Events", "/events", true),
                link("<b>Talks</b>", "/talks", false),
            ],
            footer: vec![link("Imprint", "/legal/imprint", false)],
            sign_in: Some("/_auth/sign-in?to=%2Fevents".into()),
            sign_out: None,
        }
    }

    #[test]
    fn the_header_has_the_menu_with_the_page_shown_active() {
        let header = html(&Header { frame: &frame() });
        assert!(
            header.contains(r#"<a href="/events" class="active">Events</a>"#),
            "{header}"
        );
        assert!(
            header.contains(r#"<a href="/talks">&#60;b&#62;Talks&#60;/b&#62;</a>"#),
            "{header}"
        );
        assert!(
            header.contains(r#"<a href="/_auth/sign-in?to=%2Fevents">Sign in</a>"#),
            "{header}"
        );
        assert!(!header.contains("Sign out"), "{header}");
    }

    #[test]
    fn signed_in_the_header_offers_to_sign_out() {
        let signed_in = Frame {
            sign_in: None,
            sign_out: Some("/_auth/sign-out".into()),
            ..frame()
        };
        let header = html(&Header { frame: &signed_in });
        assert!(
            header.contains(
                r#"<form method="post" action="/_auth/sign-out"><button>Sign out</button></form>"#
            ),
            "{header}"
        );
        assert!(!header.contains("Sign in"), "{header}");
    }

    #[test]
    fn the_footer_has_the_footer_links_and_is_empty_without() {
        let footer = html(&Footer { frame: &frame() });
        assert!(
            footer.contains(r#"<a href="/legal/imprint">Imprint</a>"#),
            "{footer}"
        );
        let without = Frame {
            footer: vec![],
            ..frame()
        };
        assert_eq!(html(&Footer { frame: &without }).trim(), "");
    }
}
