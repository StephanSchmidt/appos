//! The frame as the templates show it, from what the shell tells: plain
//! Rust, tested without the shell.

use crate::appos::frame::{Framed, Link};

/// What the header and the footer show.
pub struct Frame {
    /// The apps' menu entries (the region "nav").
    pub nav: Vec<Link>,
    /// The links the apps add to the region "footer".
    pub footer: Vec<Link>,
    /// Where to sign in, while nobody is.
    pub sign_in: Option<String>,
    /// Where to POST to sign out, while someone is signed in.
    pub sign_out: Option<String>,
}

impl Frame {
    /// The regions this frame shows; apps may add links to others, which
    /// a frame of your own can show (add a field here and a place in a
    /// template).
    pub fn of(framed: Framed) -> Frame {
        let mut frame = Frame {
            nav: vec![],
            footer: vec![],
            sign_in: framed.sign_in,
            sign_out: framed.sign_out,
        };
        for region in framed.regions {
            match region.name.as_str() {
                "nav" => frame.nav = region.links,
                "footer" => frame.footer = region.links,
                _ => {}
            }
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appos::frame::Region;

    fn region(name: &str, labels: &[&str]) -> Region {
        Region {
            name: name.into(),
            links: labels
                .iter()
                .map(|label| Link {
                    label: label.to_string(),
                    href: format!("/{}", label.to_lowercase()),
                    active: false,
                })
                .collect(),
        }
    }

    #[test]
    fn the_menu_and_the_footer_come_from_their_regions() {
        let framed = Framed {
            path: "/events".into(),
            title: "Events".into(),
            app: Some("events".into()),
            regions: vec![
                region("footer", &["Imprint", "Privacy"]),
                region("help", &["FAQ"]),
                region("nav", &["Events"]),
            ],
            sign_in: None,
            sign_out: Some("/_auth/sign-out".into()),
        };
        let frame = Frame::of(framed);
        let labels = |links: &[Link]| links.iter().map(|l| l.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(&frame.nav), ["Events"]);
        assert_eq!(labels(&frame.footer), ["Imprint", "Privacy"]);
        assert_eq!(frame.sign_out.as_deref(), Some("/_auth/sign-out"));
    }
}
