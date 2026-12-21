// SPDX-License-Identifier: GPL-3.0-only

//! `window.wait`: what one look at the window decides.

use gremlin_core::pytext;
use serde_json::{json, Value};

use super::find_scroll::{match_indexes, match_row};
use super::popup_calls::opt_text;
use super::seam::{find, text_arg, Seam};
use super::tree::{kind_text, Tree};
use super::{bad, class, err};
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::CallError;

/// The longest `window.wait` and its default.
pub const WAIT_MAX_MS: i64 = 30_000;
pub const WAIT_DEFAULT_MS: i64 = 10_000;
/// The gap between two looks.
pub const WAIT_POLL_MS: u64 = 40;
/// How many shown texts a time-out answer lists.
const WAIT_LAST_TEXTS: usize = 40;

/// `timeout_ms` of a `window.wait`, in range.
pub fn wait_timeout_ms(args: &Value) -> Result<u64, CallError> {
    match args.get("timeout_ms") {
        None | Some(Value::Null) => Ok(WAIT_DEFAULT_MS as u64),
        Some(v) => match v.as_i64() {
            Some(n @ 1..=WAIT_MAX_MS) => Ok(n as u64),
            _ => Err(bad(format!("window.wait timeout_ms is 1-{WAIT_MAX_MS}."))),
        },
    }
}

/// One `window.wait`'s condition and what it has seen; [`Waiter::poll`] is one look. The loop
/// around it (real-time sleeps between looks, one main-thread hop per look) is the app's.
#[derive(Debug)]
pub struct Waiter {
    pub(super) window: String,
    pub(super) program: String,
    pub(super) item: Option<String>,
    pub(super) text: Option<String>,
    pub(super) popup: Option<String>,
    pub(super) enabled: Option<bool>,
    pub(super) gone: bool,
    stable: bool,
    seen: bool,
    prev: Option<Tree>,
    pub(super) last: Vec<String>,
}

impl Waiter {
    pub fn new(args: &Value, program: &str) -> Result<Self, CallError> {
        let window = text_arg(args, "window", "window.wait")?.to_owned();
        let flag = |key: &str| -> Result<bool, CallError> {
            match args.get(key) {
                None | Some(Value::Null) => Ok(false),
                Some(Value::Bool(b)) => Ok(*b),
                Some(_) => Err(bad(format!("window.wait {key} is true or false."))),
            }
        };
        let enabled = match args.get("enabled") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(b)) => Some(*b),
            Some(_) => return Err(bad("window.wait enabled is true or false.".into())),
        };
        let (gone, stable) = (flag("gone")?, flag("stable")?);
        let item = opt_text(args, "item").map(str::to_owned);
        if enabled.is_some() && item.is_none() {
            return Err(bad("window.wait enabled needs item.".into()));
        }
        if enabled.is_some() && gone {
            return Err(bad("window.wait takes enabled or gone, not both.".into()));
        }
        wait_timeout_ms(args)?;
        Ok(Self {
            window,
            program: program.to_owned(),
            item,
            text: opt_text(args, "text").map(str::to_owned),
            popup: opt_text(args, "popup").map(str::to_owned),
            enabled,
            gone,
            stable,
            seen: false,
            prev: None,
            last: Vec::new(),
        })
    }

    /// What the call waited for, in words.
    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(i) = &self.item {
            parts.push(format!("item {}", cw::q(i)));
        }
        if let Some(t) = &self.text {
            parts.push(format!("text {}", cw::q(t)));
        }
        if let Some(p) = &self.popup {
            parts.push(format!("popup {}", cw::q(p)));
        }
        if let Some(e) = self.enabled {
            parts.push(if e { "turned on" } else { "turned off" }.to_owned());
        }
        if parts.is_empty() {
            parts.push("the window".into());
        }
        let what = parts.join(" and ");
        let what = if self.gone {
            format!("{what} to go")
        } else {
            format!("{what} to show")
        };
        if self.stable {
            format!("{what} and stay still")
        } else {
            what
        }
    }

    /// The time-out answer: what was waited for and what the window showed last.
    pub fn timeout_error(&self, waited_ms: u64) -> CallError {
        let seen = if self.last.is_empty() {
            "nothing shown".to_owned()
        } else {
            self.last.join(" | ")
        };
        err(
            format!(
                "Waited {waited_ms} ms in {} for {}; last seen: {seen}.",
                cw::q(&self.window),
                self.describe()
            ),
            "timeout",
        )
    }

    /// One look: Ok(Some(answer)) when the condition holds, Ok(None) to look again, an error
    /// when the window closed under the wait.
    pub fn poll(&mut self, seam: &dyn Seam) -> Result<Option<Value>, CallError> {
        let found = find(
            seam,
            &json!({"window": self.window}),
            "window.wait",
            &self.program,
        );
        let tree = found
            .as_ref()
            .ok()
            .filter(|w| w.visible)
            .and_then(|w| seam.items(w.ptr));
        let Some(tree) = tree else {
            // Not shown (yet, or any more).
            if self.gone {
                // The window is gone, so is everything in it.
                return Ok(Some(json!({"matched": true, "items": []})));
            }
            if self.seen {
                return Err(err(
                    format!("{} closed while waiting.", cw::q(&self.window)),
                    "not_found",
                ));
            }
            self.last = vec![format!("{} isn't shown", cw::q(&self.window))];
            return Ok(None);
        };
        self.seen = true;
        let all = cw::walk(&tree.root);
        let mut rows = Vec::new();
        let mut holds = Vec::new();
        if let Some(name) = &self.item {
            let hits = match_indexes(&all, name, "both");
            let on = match self.enabled {
                Some(want) => hits.iter().any(|&i| all[i].0.enabled == want),
                None => !hits.is_empty(),
            };
            holds.push(on);
            if on {
                rows = hits
                    .iter()
                    .take(WAIT_LAST_TEXTS)
                    .map(|&i| match_row(&tree, all[i].0, &all[i].1))
                    .collect();
            }
        }
        let shown: Vec<cw::Row> = cw::read_items(&tree.root);
        if let Some(text) = &self.text {
            let low = pytext::casefold(text);
            holds.push(shown.iter().any(|r| {
                pytext::casefold(&r.text).contains(&low)
                    || r.placeholder
                        .as_deref()
                        .is_some_and(|p| pytext::casefold(p).contains(&low))
            }));
        }
        if let Some(name) = &self.popup {
            let low = pytext::casefold(name);
            // The popup's name or its kind (S117) matches.
            holds.push(all.iter().any(|(it, _)| {
                it.classes & class::POPUP != 0 && {
                    let e = tree.extra(it.id);
                    pytext::casefold(&e.popup.clone().unwrap_or_else(|| "popup".into())) == low
                        || pytext::casefold(&kind_text(&e)) == low
                }
            }));
        }
        self.last = shown
            .iter()
            .map(|r| r.text.clone())
            .filter(|t| !t.is_empty())
            .take(WAIT_LAST_TEXTS)
            .collect();
        let met = if self.gone {
            // Nothing named: the window itself must go, and it is still shown here (the
            // not-shown case returned above), so an empty list is never vacuously met.
            !holds.is_empty() && holds.iter().all(|h| !h)
        } else {
            holds.iter().all(|h| *h)
        };
        let still = self.prev.as_ref() == Some(&tree);
        self.prev = Some(tree);
        if met && (!self.stable || still) {
            return Ok(Some(json!({"matched": true, "items": rows})));
        }
        Ok(None)
    }
}
