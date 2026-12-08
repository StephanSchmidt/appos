//! What a sign-in kit counts (`attempts`, wit-auth/auth.wit). A kit runs
//! in a fresh sandbox per step and keeps nothing, so what it must count
//! from one step to the next, like wrong codes or mails to one address,
//! the shell counts for it: each kit its own, in memory, a key for at most
//! a day. A restart forgets them; the limits they hold are for minutes and
//! hours, not for good.
//!
//! The memory is bounded: at most MAX_KEYS keys a kit, each kept as its
//! SHA-256 and a count, however long the kit made it. When they are all
//! alive, a new key is refused (FULL, more than any limit) rather than an
//! old one dropped: dropping would let a flood of new keys wipe the counts
//! a limit rests on. A sign-in that limits tries then turns new tries away
//! until keys expire, and the log says so once; counting goes on for the
//! keys it has.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use sha2::{Digest, Sha256};

use crate::terminal_errorln as eprintln;

/// Keys a kit may have at once: some 60 bytes each, about 6 MB in all.
const MAX_KEYS: usize = 100_000;
/// What `bump` answers for a new key when all are alive: more than any
/// limit.
pub const FULL: u32 = u32::MAX;
/// The longest a key lives.
const MAX_SECS: u32 = 24 * 60 * 60;
/// Dropping the expired keys goes through them all: at most once a second.
const PURGE_EVERY: Duration = Duration::from_secs(1);

/// One sign-in kit's counts.
pub struct Attempts {
    /// The kit's id, for the log.
    kit: String,
    max: usize,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    counts: HashMap<[u8; 32], Count>,
    /// When the expired keys were last dropped.
    purged: Option<Instant>,
    /// A new key was refused, and the log said so.
    full: bool,
}

struct Count {
    n: u32,
    until: Instant,
}

impl Attempts {
    pub fn new(kit: &str) -> Attempts {
        Attempts { kit: kit.into(), max: MAX_KEYS, kept: Mutex::default() }
    }

    /// How often `key` was bumped while it lives; 0 if never, or expired.
    pub fn count(&self, key: &str, now: Instant) -> u32 {
        self.kept.lock().counts.get(&digest(key)).filter(|c| c.until > now).map_or(0, |c| c.n)
    }

    /// Counts `key` once more and answers how often it was, this time
    /// included. The first bump gives it `secs` to live, at most a day;
    /// later ones don't extend it.
    pub fn bump(&self, key: &str, secs: u32, now: Instant) -> u32 {
        let key = digest(key);
        let mut kept = self.kept.lock();
        if let Some(c) = kept.counts.get_mut(&key).filter(|c| c.until > now) {
            c.n = c.n.saturating_add(1);
            return c.n;
        }
        if !kept.counts.contains_key(&key) && kept.counts.len() >= self.max {
            kept.purge(now);
            if kept.counts.len() >= self.max {
                if !kept.full {
                    eprintln!("sign-in: {} counts {} keys, as many as the shell keeps: new ones count as too many until some expire", self.kit, self.max);
                    kept.full = true;
                }
                return FULL;
            }
        }
        kept.full = false;
        kept.counts.insert(key, Count { n: 1, until: now + Duration::from_secs(secs.min(MAX_SECS).into()) });
        1
    }
}

impl Kept {
    /// Drops the expired keys, at most once in PURGE_EVERY.
    fn purge(&mut self, now: Instant) {
        if self.purged.is_some_and(|p| now.duration_since(p) < PURGE_EVERY) {
            return;
        }
        self.counts.retain(|_, c| c.until > now);
        self.purged = Some(now);
    }
}

fn digest(key: &str) -> [u8; 32] {
    Sha256::digest(key.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn a_key_counts_until_it_expires() {
        let a = Attempts::new("acme-sign-in");
        let t = Instant::now();
        assert_eq!(a.count("wrong:ann", t), 0, "never bumped");
        assert_eq!(a.bump("wrong:ann", 60, t), 1);
        assert_eq!(a.bump("wrong:ann", 600, t + secs(30)), 2, "a later bump doesn't extend it");
        assert_eq!((a.count("wrong:ann", t + secs(59)), a.count("wrong:bob", t)), (2, 0));
        assert_eq!(a.count("wrong:ann", t + secs(60)), 0, "expired");
        assert_eq!(a.bump("wrong:ann", 60, t + secs(60)), 1, "and counts anew");

        a.bump("long", u32::MAX, t);
        assert_eq!(a.count("long", t + secs(24 * 60 * 60 - 1)), 1);
        assert_eq!(a.count("long", t + secs(24 * 60 * 60)), 0, "at most a day");
    }

    #[test]
    fn when_all_keys_are_alive_a_new_one_counts_as_too_many() {
        let a = Attempts { max: 2, ..Attempts::new("acme-sign-in") };
        let t = Instant::now();
        a.bump("soon", 1, t);
        a.bump("later", 60, t);
        let at = |ms: u64| t + Duration::from_millis(ms);
        assert_eq!(a.bump("new", 60, at(900)), FULL, "not kept");
        assert_eq!(a.count("new", at(900)), 0);
        assert_eq!(a.bump("later", 60, at(900)), 2, "the keys it has go on counting");
        assert_eq!(a.bump("new", 60, at(1500)), FULL, "\"soon\" expired, but it's not a second since the last look");
        assert_eq!(a.bump("new", 60, at(1900)), 1, "expired keys make room");
        assert_eq!(a.kept.lock().counts.len(), 2);
    }
}
