// SPDX-License-Identifier: GPL-3.0-only

//! Calls per window open (01 S229, `Calls per window open` of the Response Times row): each
//! window or page open writes ONE RESPONSE line, the time from the command to the first frame split
//! into the open steps (`open.command`, `open.create`, `open.first_frame`, placed by QML's
//! `windowTrace.response*` calls in `qml/helpers.js` and `qml/PageLoader.qml`).
//!
//! The call count (the number of calls the window's QML made into the program, the 10 most called
//! by name) is NOT built: setting 37's check found no one place that counts them. Every
//! invokable of a cxx-qt object is its own generated meta-method, no base class or engine hook
//! sits in front of them, and the QML profiler needs the debug server, which the program does not
//! run unasked. The line ends after the steps (the spec's answer to a failed check).
//!
//! The records are kept only while the part is selected ([`super::open_event`] asks before it calls
//! here); an open that never reaches its first frame (the window was hidden or closed) is dropped.

use std::time::Duration;

/// The step ids QML names (placed by this group; listed in `trace_response::STEPS` by FT-ROWS).
pub(super) const COMMAND: &str = "open.command";
pub(super) const CREATE: &str = "open.create";
pub(super) const FIRST_FRAME: &str = "open.first_frame";

/// Opens kept at once (an open that never ends cannot grow the list).
const OPEN_MAX: usize = 8;

/// Whether `id` is one of the open steps.
pub(super) fn is_open_step(id: &str) -> bool {
    id == COMMAND || id == CREATE || id == FIRST_FRAME
}

/// What QML tells, as the `windowTrace.response*` calls it comes through.
#[derive(Clone, Copy, Debug)]
pub(super) enum Event<'a> {
    /// `responseMark(id, name)`.
    Mark(&'a str, &'a str),
    /// `responseSince(id, name)`.
    Since(&'a str, &'a str),
    /// `responseBegin(id, name)`.
    Begin(&'a str, &'a str),
    /// `responseEnd(id)`: the name is not told.
    End(&'a str),
    /// `responseDrop(id, name)`: the open is given up.
    Drop(&'a str, &'a str),
}

/// One open on its way.
struct Open {
    name: String,
    started: Duration,
    command: Option<Duration>,
    create_began: Option<Duration>,
    create: Option<Duration>,
    frame_marked: Option<Duration>,
}

/// The opens on their way.
#[derive(Default)]
pub(super) struct Opens(Vec<Open>);

impl Opens {
    pub(super) const fn new() -> Self {
        Self(Vec::new())
    }
}

fn ms(d: Duration) -> u128 {
    d.as_millis()
}

impl Opens {
    fn find(&mut self, name: &str) -> Option<&mut Open> {
        self.0.iter_mut().find(|o| o.name == name)
    }

    fn start(&mut self, name: &str, now: Duration) {
        self.0.retain(|o| o.name != name);
        if self.0.len() == OPEN_MAX {
            self.0.remove(0);
        }
        self.0.push(Open {
            name: name.to_owned(),
            started: now,
            command: None,
            create_began: None,
            create: None,
            frame_marked: None,
        });
    }

    /// One event at `now` (the program clock). The finished open's name and line detail, when
    /// this event is the first frame that ends it.
    pub(super) fn apply(&mut self, event: Event<'_>, now: Duration) -> Option<(String, String)> {
        match event {
            Event::Mark(COMMAND, name) => {
                self.start(name, now);
            }
            Event::Since(COMMAND, name) => {
                if let Some(open) = self.find(name) {
                    open.command = Some(now.saturating_sub(open.started));
                }
            }
            Event::Begin(CREATE, name) => {
                if let Some(open) = self.find(name) {
                    open.create_began = Some(now);
                }
            }
            Event::End(CREATE) => {
                if let Some(open) = self.0.iter_mut().find(|o| o.create_began.is_some()) {
                    let began = open.create_began.take().unwrap_or(now);
                    open.create = Some(now.saturating_sub(began));
                }
            }
            Event::Mark(FIRST_FRAME, name) => {
                // A page that loaded with no command seen still has its first frame.
                if self.find(name).is_none() {
                    self.start(name, now);
                }
                if let Some(open) = self.find(name) {
                    open.frame_marked = Some(now);
                }
            }
            Event::Since(FIRST_FRAME, name) => {
                let at = self.0.iter().position(|o| o.name == name)?;
                let open = self.0.remove(at);
                let frame = now.saturating_sub(open.frame_marked?);
                let detail = line(&open, now.saturating_sub(open.started), frame);
                return Some((open.name, detail));
            }
            Event::Drop(id, name) if is_open_step(id) => self.0.retain(|o| o.name != name),
            _ => {}
        }
        None
    }

    #[cfg(test)]
    pub(super) fn waiting(&self) -> usize {
        self.0.len()
    }
}

/// The detail of an open's RESPONSE line (its name is the control column): `opened in 812 ms ·
/// command to component 40 ms · window made 520 ms · first frame 252 ms`. A step that did not
/// happen (a page makes no window) is left out.
fn line(open: &Open, total: Duration, frame: Duration) -> String {
    let mut fields = vec![format!("opened in {} ms", ms(total))];
    for (what, took) in [
        ("command to component", open.command),
        ("window made", open.create),
        ("first frame", Some(frame)),
    ] {
        if let Some(took) = took {
            fields.push(format!("{what} {} ms", ms(took)));
        }
    }
    fields.join(" · ")
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wiring_tests;
