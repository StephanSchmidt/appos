//! The slots apps own, at the path of each one's page; review is the
//! platform's own page, /book/<draft>. The kit's fake (booking-fake/) links
//! to the same pages.

use crate::types::Slot;

pub const SLOTS: &[(Slot, &str)] = &[
    (Slot::Choose, "/packages"),
    (Slot::Configure, "/workspace/configure"),
    (Slot::Terms, "/packages/terms"),
    (Slot::Setup, "/workspace/setup"),
];
