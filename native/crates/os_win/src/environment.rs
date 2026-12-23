// SPDX-License-Identifier: GPL-3.0-only

//! The start environment (01 S238): what Windows and the PC are like at this start, read now.
//! Windows version and update number, administrator or not, local or Remote Desktop session,
//! the graphics cards with their driver versions, the power plan and Efficiency mode. The
//! screens and Qt's drawing method are handed in (the program owns them); this file only adds
//! them to the section. The computer name is never read: nothing here names the PC (S238).
//!
//! The reads are the registry's (HKLM, read only) and four Windows calls; nothing is changed.

use serde_json::{json, Value};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessInformation, ProcessPowerThrottling,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE,
};
use windows::Win32::UI::Shell::IsUserAnAdmin;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};

use crate::registry;

const VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
/// The display adapters' device class: one numbered subkey per adapter.
const DISPLAY_CLASS_KEY: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
const POWER_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes";

/// The Windows power plans that have a fixed id.
const PLANS: [(&str, &str); 4] = [
    ("381b4222-f694-41f0-9685-ff5bb260df2e", "Balanced"),
    ("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "High performance"),
    ("a1841308-3541-4fab-bc81-f71556f20b4a", "Power saver"),
    (
        "e9a42b02-d5df-448d-aa00-03f14749eb61",
        "Ultimate Performance",
    ),
];

/// One graphics card and the version of its driver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    pub driver_version: String,
}

/// The environment section's values.
#[derive(Clone, Debug, PartialEq)]
pub struct Environment {
    pub product: String,
    pub display_version: String,
    pub build: String,
    /// The update number (the build's revision), "" when Windows doesn't give one.
    pub update: String,
    pub administrator: bool,
    /// `"local"` or `"remote desktop"`.
    pub session: String,
    pub cards: Vec<Card>,
    pub screens: Value,
    pub power_plan: String,
    pub power_plan_id: String,
    /// The program's own Efficiency mode (execution-speed throttling); None when unreadable.
    pub efficiency_mode: Option<bool>,
    pub qt_drawing: String,
}

impl Environment {
    /// The facts section: field names are the `env.changes` paths.
    pub fn to_json(&self) -> Value {
        json!({
            "windows": {
                "product": self.product,
                "display_version": self.display_version,
                "build": self.build,
                "update": self.update,
            },
            "administrator": self.administrator,
            "session": self.session,
            "graphics": self
                .cards
                .iter()
                .map(|c| json!({"name": c.name, "driver_version": c.driver_version}))
                .collect::<Vec<_>>(),
            "screens": self.screens,
            "power_plan": {"name": self.power_plan, "id": self.power_plan_id},
            "efficiency_mode": self.efficiency_mode,
            "qt_drawing": self.qt_drawing,
        })
    }
}

/// Reads the environment now. `qt_drawing` and `screens` come from the program.
pub fn read(qt_drawing: &str, screens: Value) -> Environment {
    let text = |name: &str| registry::value(VERSION_KEY, name).unwrap_or_default();
    let (power_plan, power_plan_id) =
        power_plan_of(&registry::value(POWER_KEY, "ActivePowerScheme").unwrap_or_default());
    Environment {
        product: text("ProductName"),
        display_version: text("DisplayVersion"),
        build: text("CurrentBuildNumber"),
        update: text("UBR"),
        administrator: is_administrator(),
        session: session_of(is_remote_session()).to_owned(),
        cards: graphics_cards(&registry::subkeys(DISPLAY_CLASS_KEY), &|key, name| {
            registry::value(&format!(r"{DISPLAY_CLASS_KEY}\{key}"), name)
        }),
        screens,
        power_plan,
        power_plan_id,
        efficiency_mode: efficiency_mode(),
        qt_drawing: qt_drawing.to_owned(),
    }
}

/// `"remote desktop"` for a Remote Desktop session, else `"local"`.
pub fn session_of(remote: bool) -> &'static str {
    if remote {
        "remote desktop"
    } else {
        "local"
    }
}

/// The plan's name and id for the active scheme's text: a plan Windows names by its id gets
/// its name; any other is `"custom"` with its id. An empty text gives `("unknown", "")`.
pub fn power_plan_of(active: &str) -> (String, String) {
    let id = active
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .to_lowercase();
    if id.is_empty() {
        return ("unknown".to_owned(), String::new());
    }
    let name = PLANS
        .iter()
        .find(|(known, _)| *known == id)
        .map_or("custom", |(_, name)| name);
    (name.to_owned(), id)
}

/// The cards among the display class's subkeys: the numbered ones only (the class also has
/// `Configuration` and `Properties`), in order, each with the adapter's name and driver
/// version as `value(subkey, field)` gives them; a numbered key with no name is left out.
pub fn graphics_cards(
    subkeys: &[String],
    value: &dyn Fn(&str, &str) -> Option<String>,
) -> Vec<Card> {
    let mut keys: Vec<&String> = subkeys
        .iter()
        .filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()))
        .collect();
    keys.sort();
    keys.into_iter()
        .filter_map(|key| {
            let name = value(key, "DriverDesc").filter(|n| !n.is_empty())?;
            Some(Card {
                name,
                driver_version: value(key, "DriverVersion").unwrap_or_default(),
            })
        })
        .collect()
}

/// Whether the program runs as administrator (also the doctor's access check, 01 S237).
pub fn is_administrator() -> bool {
    // SAFETY: takes no arguments and only reads the caller's token.
    unsafe { IsUserAnAdmin() }.as_bool()
}

fn is_remote_session() -> bool {
    // SAFETY: a metric read; no pointers.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// Whether this process asked Windows to run it at reduced speed (Efficiency mode).
fn efficiency_mode() -> Option<bool> {
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    };
    // SAFETY: `state` is a valid out buffer of exactly the size given; the handle is the
    // current process's pseudo handle, which needs no closing.
    unsafe {
        GetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw mut state).cast::<core::ffi::c_void>(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .ok()?;
    let speed = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    Some(state.ControlMask & speed != 0 && state.StateMask & speed != 0)
}

#[cfg(test)]
mod tests;
