// SPDX-License-Identifier: GPL-3.0-only

//! The System row's events and line texts (01 S228): sleep and wake, a display off or on, the
//! session locked or unlocked, a Remote Desktop session starting or ending, a screen added,
//! removed or changed, and the clock jumping. No Windows calls here: `gremlin_os_win`'s
//! `system_watch` reads them and hands events in; `app`'s `system_row` writes the lines.

/// A clock change of more than this many seconds, wall clock against the monotonic one, is a
/// jump (S228).
pub const CLOCK_JUMP_SECONDS: f64 = 2.0;

/// One thing the System row reports.
#[derive(Clone, Debug, PartialEq)]
pub enum SystemEvent {
    Sleep,
    Wake,
    DisplayOff,
    DisplayOn,
    Locked,
    Unlocked,
    RemoteStart,
    RemoteEnd,
    ScreenAdded {
        name: String,
        size: [u32; 2],
        scale: u32,
    },
    ScreenRemoved {
        name: String,
    },
    ScreenChanged {
        name: String,
        before: ([u32; 2], u32),
        after: ([u32; 2], u32),
    },
    ClockJump {
        seconds: f64,
    },
}

/// One screen as the watcher reads it: Windows' name (`\\.\DISPLAY2`), size in pixels and the
/// scale in percent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub name: String,
    pub size: [u32; 2],
    pub scale: u32,
}

fn shape(size: [u32; 2], scale: u32) -> String {
    format!("{}x{} at {scale} %", size[0], size[1])
}

/// The detail text of a SYSTEM line (the control column is "Program").
pub fn line(event: &SystemEvent) -> String {
    match event {
        SystemEvent::Sleep => "PC going to sleep".to_owned(),
        SystemEvent::Wake => "PC woke up".to_owned(),
        SystemEvent::DisplayOff => "displays turned off".to_owned(),
        SystemEvent::DisplayOn => "displays turned on".to_owned(),
        SystemEvent::Locked => "session locked".to_owned(),
        SystemEvent::Unlocked => "session unlocked".to_owned(),
        SystemEvent::RemoteStart => "Remote Desktop session started".to_owned(),
        SystemEvent::RemoteEnd => "Remote Desktop session ended".to_owned(),
        SystemEvent::ScreenAdded { name, size, scale } => {
            format!("display {name} added: {}", shape(*size, *scale))
        }
        SystemEvent::ScreenRemoved { name } => format!("display {name} removed"),
        SystemEvent::ScreenChanged {
            name,
            before,
            after,
        } => format!(
            "display {name} changed: {} -> {}",
            shape(before.0, before.1),
            shape(after.0, after.1)
        ),
        SystemEvent::ClockJump { seconds } => format!(
            "clock jumped {} {:.1} s",
            if *seconds < 0.0 { "back" } else { "forward" },
            seconds.abs()
        ),
    }
}

/// What changed between two screen lists, matched by name: removed screens (in the old
/// order), then added ones, then changed ones (in the new order).
pub fn diff_screens(before: &[Screen], after: &[Screen]) -> Vec<SystemEvent> {
    let mut events = Vec::new();
    for old in before {
        if !after.iter().any(|s| s.name == old.name) {
            events.push(SystemEvent::ScreenRemoved {
                name: old.name.clone(),
            });
        }
    }
    for new in after {
        match before.iter().find(|s| s.name == new.name) {
            None => events.push(SystemEvent::ScreenAdded {
                name: new.name.clone(),
                size: new.size,
                scale: new.scale,
            }),
            Some(old) if old.size != new.size || old.scale != new.scale => {
                events.push(SystemEvent::ScreenChanged {
                    name: new.name.clone(),
                    before: (old.size, old.scale),
                    after: (new.size, new.scale),
                });
            }
            Some(_) => {}
        }
    }
    events
}

/// The clock jump between two readings: the seconds the wall clock moved beyond the monotonic
/// one (negative = back), when that is more than [`CLOCK_JUMP_SECONDS`].
pub fn clock_jump(wall_seconds: f64, monotonic_seconds: f64) -> Option<f64> {
    let jump = wall_seconds - monotonic_seconds;
    (jump.abs() > CLOCK_JUMP_SECONDS).then_some(jump)
}

#[cfg(test)]
mod tests;
