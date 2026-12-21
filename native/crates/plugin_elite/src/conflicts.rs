// SPDX-License-Identifier: GPL-3.0-only
//! The conflict list (S34): every control used by two commands that are active at the same time.
//!
//! The rule is VoidCompass's and EliteIntel's (BindForge) together. Sources, as fetched on
//! 2026-12-20 (research: claude/audits/2026-12-19-plugins-gripes/research/conflicts-C1.md):
//! - VoidCompass `src/voidcompass/helm/rules.py` ("VC rules.py" below);
//! - EliteIntel `bindforge/rules/BindingConflictRules.java` ("EI Rules"),
//!   `BindingConflictScanner.java` ("EI Scanner") and `GameConflictMatrix.java` ("EI Matrix");
//! - marwatk/elite-dangerous-bindings `src/app/core/binds/contexts.ts` ("MW contexts").
//!
//! Two slots clash when they hold the same control (device, key and exactly its modifiers), with
//! the same tap or hold (VC rules.py:4-15, 243-245; EI Scanner:11-18; MW analysis.ts:42-45), and
//! the two commands are live at the same time. A pair is listed when:
//! 1. **blocking**: the map camera and the panel keys, Select and quick comms, or a panel / map
//!    key and the panel keys: the game fires both (VC rules.py:105-150; EI Rules:300-304, 335-399);
//! 2. else not when Frontier binds the two to one key on purpose (MW contexts.ts:134-169);
//! 3. **elite**: Elite's own rebind check warns about the two groups (VC rules.py:52-99; EI
//!    Matrix:29-78, 94-99): it only ever adds a pair;
//! 4. **clash**: both commands are in the same situation ([`situation`]).
//!
//! Where the tools differ, the union of their real clashes is taken (lead, 2026-12-20); see
//! [`situation`] for the one place a tool's fallback is not followed.
//!
//! Controls are compared by the signs of [`in_use::sign_of_slot`] plus the hold. A whole axis and
//! one half of the same axis conflict (a half is part of the whole); two halves (upper, lower) of
//! one axis do not. A command using one control in two of its own slots is not a conflict with
//! itself. Not checked (no sign): a physical stick control held with a modifier.

use crate::binds::Command;
use crate::commands::CommandInfo;
use crate::dispatch::{Plugin, PluginError};
use crate::hardware::{self, Kind, Mappings};
use crate::in_use::{area_shown, sign_of_slot};
use crate::offer;
use crate::vjoy_order::VjoyOrder;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Most pairs one reply carries (a keybinds file with everything on one button would otherwise
/// give a very long list).
const MAX_PAIRS: usize = 2_000;

// ---- The rule's tables (each from its tool and line) ------------------------------------------

/// The Interface Mode commands: the panel that has focus reads them (VC rules.py:30-31;
/// EI Rules:80-83). Any `UI_` command counts too (VC rules.py:107-108, 123-125; EI Rules:421-423).
const INTERFACE_MODE: [&str; 11] = [
    "UI_Up",
    "UI_Down",
    "UI_Left",
    "UI_Right",
    "UI_Select",
    "UI_Back",
    "UI_Toggle",
    "CycleNextPanel",
    "CyclePreviousPanel",
    "CycleNextPage",
    "CyclePreviousPage",
];

/// The quick comms panel in each vehicle (VC rules.py:25; EI Rules:28-29).
const QUICK_COMMS: [&str; 3] = [
    "QuickCommsPanel",
    "QuickCommsPanel_Buggy",
    "QuickCommsPanel_Humanoid",
];

/// Keys that change what the interface shows: they stay live while a panel is open
/// (VC rules.py:26-29; EI Rules:50-56).
const INTERFACE_SWITCH: [&str; 15] = [
    "FocusLeftPanel",
    "FocusLeftPanel_Buggy",
    "FocusCommsPanel",
    "FocusCommsPanel_Buggy",
    "FocusCommsPanel_Humanoid",
    "FocusRadarPanel",
    "FocusRadarPanel_Buggy",
    "FocusRightPanel",
    "FocusRightPanel_Buggy",
    "GalaxyMapOpen",
    "GalaxyMapOpen_Buggy",
    "GalaxyMapOpen_Humanoid",
    "SystemMapOpen",
    "SystemMapOpen_Buggy",
    "SystemMapOpen_Humanoid",
];

/// Screens of their own, by the group the game's Controls screen lists them under, with the words
/// shown. A screen's controls are live only while it is up, so they clash only with each other.
/// EI Rules:244-246 (own-screen groups: Free Camera, Store Camera, Multi-Crew, Holo-Me, both
/// scanners, colonisation placement) and 522-523 (modal groups, also VC rules.py:32); the map,
/// Camera Suite and Playlist are sub-states in both tools (VC rules.py:141-145, "Cam",
/// "GalnetAudio"; EI Rules:481-504) and their own contexts in MW contexts.ts:11-28, 89-96.
const SCREENS: [(&str, &str); 10] = [
    ("Galaxy Map", "Galaxy and System Map"),
    ("Camera Suite", "Camera Suite"),
    ("Free Camera", "Free Camera"),
    ("Holo-Me", "Holo-Me"),
    ("Playlist", "Galnet audio (Playlist)"),
    ("Store Camera", "Store"),
    (
        "System Colonisation Facility Placement",
        "Colonisation placement",
    ),
    (
        "Full Spectrum System Scanner",
        "Full Spectrum System Scanner",
    ),
    ("Detailed Surface Scanner", "Detailed Surface Scanner"),
    ("Multi-Crew", "Multi-crew"),
];

/// Elite's own rebind check: per area, a group and the groups it warns about when they share a
/// control, as tested pair by pair in the game on 2026-07-30 (VC rules.py:62-92; EI Matrix:29-78;
/// the same table in both). Groups are compared inside one area only (VC rules.py:95-99;
/// EI Matrix:94-99).
const GAME_WARNS: [(&str, &str, &[&str]); 25] = [
    (
        "general",
        "Interface Mode",
        &["Holo-Me", "Playlist", "Store Camera"],
    ),
    ("general", "Galaxy Map", &["Playlist"]),
    (
        "general",
        "Camera Suite",
        &["Holo-Me", "Playlist", "Store Camera"],
    ),
    (
        "general",
        "Free Camera",
        &["Holo-Me", "Playlist", "Store Camera"],
    ),
    ("general", "Holo-Me", &["Playlist"]),
    (
        "ship",
        "Mouse Controls",
        &[
            "Flight Rotation",
            "Flight Thrust",
            "Alternate Flight Controls",
            "Flight Throttle",
            "Flight Landing Overrides",
            "Flight Miscellaneous",
            "Targeting",
            "Weapons",
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
            "Fighter Orders",
        ],
    ),
    (
        "ship",
        "Flight Rotation",
        &[
            "Flight Thrust",
            "Flight Throttle",
            "Flight Miscellaneous",
            "Targeting",
            "Weapons",
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
        ],
    ),
    (
        "ship",
        "Flight Thrust",
        &[
            "Flight Throttle",
            "Flight Miscellaneous",
            "Targeting",
            "Weapons",
            "Cooling",
            "Mode Switches",
            "Multi-Crew",
        ],
    ),
    (
        "ship",
        "Alternate Flight Controls",
        &[
            "Flight Miscellaneous",
            "Targeting",
            "Weapons",
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
        ],
    ),
    (
        "ship",
        "Flight Throttle",
        &[
            "Flight Miscellaneous",
            "Targeting",
            "Weapons",
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
        ],
    ),
    (
        "ship",
        "Flight Landing Overrides",
        &["Mode Switches", "Multi-Crew"],
    ),
    (
        "ship",
        "Flight Miscellaneous",
        &[
            "Targeting",
            "Weapons",
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
        ],
    ),
    (
        "ship",
        "Targeting",
        &[
            "Weapons",
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
        ],
    ),
    (
        "ship",
        "Weapons",
        &[
            "Cooling",
            "Miscellaneous",
            "Mode Switches",
            "Multi-Crew",
            "Detailed Surface Scanner",
        ],
    ),
    (
        "ship",
        "Cooling",
        &["Miscellaneous", "Mode Switches", "Multi-Crew"],
    ),
    ("ship", "Miscellaneous", &["Mode Switches", "Multi-Crew"]),
    (
        "ship",
        "Mode Switches",
        &["Headlook Mode", "Multi-Crew", "Detailed Surface Scanner"],
    ),
    ("ship", "Headlook Mode", &["Multi-Crew"]),
    (
        "srv",
        "Driving",
        &[
            "Driving Targeting",
            "Drive Throttle",
            "Driving Miscellaneous",
            "Driving Mode Switches",
        ],
    ),
    (
        "srv",
        "Driving Targeting",
        &[
            "Drive Throttle",
            "Driving Miscellaneous",
            "Driving Mode Switches",
        ],
    ),
    ("srv", "Driving Turret Controls", &["Driving Mode Switches"]),
    (
        "srv",
        "Drive Throttle",
        &["Driving Miscellaneous", "Driving Mode Switches"],
    ),
    ("srv", "Driving Miscellaneous", &["Driving Mode Switches"]),
    (
        "on-foot",
        "On Foot",
        &["On Foot Mode Switches", "On Foot Emotes"],
    ),
    ("on-foot", "On Foot Mode Switches", &["On Foot Emotes"]),
];

/// Pairs Frontier binds to one control on purpose: the game picks which one acts from what the
/// commander is doing (MW contexts.ts:134-169; the first four on-foot pairs also EI Rules:194-199).
const SHARED_BY_DESIGN: [(&str, &str); 34] = [
    ("SteeringAxis", "BuggyRollAxisRaw"),
    ("SteerLeftButton", "BuggyRollLeftButton"),
    ("SteerRightButton", "BuggyRollRightButton"),
    ("BuggySecondaryFireButton", "SelectTarget_Buggy"),
    (
        "HumanoidPrimaryInteractButton",
        "HumanoidToggleMissionHelpPanelButton",
    ),
    (
        "HumanoidPrimaryInteractButton",
        "HumanoidConflictContextualUIButton",
    ),
    (
        "HumanoidConflictContextualUIButton",
        "HumanoidToggleMissionHelpPanelButton",
    ),
    ("HumanoidPrimaryInteractButton", "HumanoidReloadButton"),
    (
        "HumanoidPrimaryInteractButton",
        "HumanoidToggleToolModeButton",
    ),
    ("HumanoidReloadButton", "HumanoidToggleToolModeButton"),
    (
        "HumanoidReloadButton",
        "HumanoidToggleMissionHelpPanelButton",
    ),
    (
        "HumanoidToggleMissionHelpPanelButton",
        "HumanoidToggleToolModeButton",
    ),
    (
        "HumanoidOpenAccessPanelButton",
        "HumanoidPrimaryInteractButton",
    ),
    ("HumanoidOpenAccessPanelButton", "HumanoidReloadButton"),
    (
        "HumanoidOpenAccessPanelButton",
        "HumanoidToggleMissionHelpPanelButton",
    ),
    (
        "HumanoidOpenAccessPanelButton",
        "HumanoidToggleToolModeButton",
    ),
    (
        "HumanoidActivateSuitAbilityButton",
        "HumanoidToggleFlashlightButton",
    ),
    ("HumanoidEmoteSlot1", "HumanoidEmoteWheelButton"),
    ("HumanoidEmoteSlot1", "HumanoidPulseScanButton"),
    ("HumanoidEmoteWheelButton", "HumanoidPulseScanButton"),
    ("HumanoidEmoteWheelButton", "HumanoidItemWheelButton"),
    ("HumanoidEmoteSlot1", "HumanoidSwitchWeapon"),
    ("HumanoidCrouchButton", "HumanoidSecondaryInteractButton"),
    (
        "HumanoidSwitchToCompAnalyser",
        "HumanoidToggleShieldBoosterModuleButton",
    ),
    (
        "HumanoidSwitchToCompAnalyser",
        "HumanoidToggleWeaponBoosterModuleButton",
    ),
    (
        "HumanoidSwitchToRechargeTool",
        "HumanoidToggleShieldBoosterModuleButton",
    ),
    (
        "HumanoidSwitchToSuitTool",
        "HumanoidToggleJumpAssistModuleButton",
    ),
    ("PhotoCameraToggle", "PhotoCameraToggle_Buggy"),
    ("PhotoCameraToggle", "PhotoCameraToggle_Humanoid"),
    ("PhotoCameraToggle_Buggy", "PhotoCameraToggle_Humanoid"),
    ("FocusDistanceInc", "FreeCamZoomIn"),
    ("FocusDistanceDec", "FreeCamZoomOut"),
    (
        "MultiCrewCockpitUICycleForward",
        "MultiCrewPrimaryUtilityFire",
    ),
    (
        "MultiCrewCockpitUICycleBackward",
        "MultiCrewSecondaryUtilityFire",
    ),
];

/// Controls Frontier's file carries but the game's Controls screen does not offer (the suit's
/// modules and pips, the Free Camera's focus distance): the commander can't see or change them in
/// the game, so a key they share is not reported (EI Rules:201-216). VoidCompass has no such list
/// and would report them (the on-foot pips on 4-6 against the tools, focus distance on the arrows
/// against the ship's pips in Frontier's own default preset); EliteIntel's answer is taken.
const OFF_THE_GAMES_SCREEN: [&str; 11] = [
    "HumanoidPulseScanButton",
    "HumanoidActivateSuitAbilityButton",
    "HumanoidToggleShieldBoosterModuleButton",
    "HumanoidToggleWeaponBoosterModuleButton",
    "HumanoidToggleJumpAssistModuleButton",
    "HumanoidIncreaseWeaponsPowerButton",
    "HumanoidIncreaseSystemsPowerButton",
    "HumanoidIncreaseEnginesPowerButton",
    "HumanoidResetPowerDistributionButton",
    "FocusDistanceInc",
    "FocusDistanceDec",
];

/// What two commands on one control do to each other, in words (VC rules.py:44-50;
/// EI Rules:95-98).
const CURATED: [(&str, &str, &str); 4] = [
    (
        "DeployHardpointToggle",
        "LandingGearToggle",
        "Deploying the hardpoints also toggles the landing gear.",
    ),
    (
        "DeployHardpointToggle",
        "ToggleCargoScoop",
        "Deploying the hardpoints also toggles the cargo scoop.",
    ),
    (
        "LandingGearToggle",
        "ToggleCargoScoop",
        "Toggling the landing gear also toggles the cargo scoop.",
    ),
    (
        "Supercruise",
        "Hyperspace",
        "Supercruise and hyperspace share a control: which jump you get depends on the target.",
    ),
];

// ---- The rule -----------------------------------------------------------------------------------

fn same_pair(a: &str, b: &str, x: &str, y: &str) -> bool {
    (a == x && b == y) || (a == y && b == x)
}

fn is_interface_mode(id: &str) -> bool {
    INTERFACE_MODE.contains(&id) || id.starts_with("UI_")
}

/// The galaxy / system map camera (VC rules.py:102-103; EI Rules:389-395).
fn is_map_camera(id: &str) -> bool {
    ["CamTranslate", "CamPitch", "CamYaw", "CamZoom"]
        .iter()
        .any(|p| id.starts_with(p))
        || id == "GalaxyMapHome"
}

/// Why a pair is blocking (VC rules.py:110-119, 148-150; EI Rules:300-304, 335-338, 350-353,
/// 374-377): words for the situation and for the list. `None` when it is not.
fn blocking(a: &str, b: &str) -> Option<(&'static str, &'static str)> {
    let either =
        |f: &dyn Fn(&str) -> bool, g: &dyn Fn(&str) -> bool| (f(a) && g(b)) || (f(b) && g(a));
    let ui = |id: &str| id.starts_with("UI_");
    if either(&is_map_camera, &ui) {
        return Some((
            "Galaxy and System Map",
            "In the galaxy and system maps both are live, so map movement and panel moves fight each other.",
        ));
    }
    if either(&|id: &str| id == "UI_Select", &|id: &str| {
        QUICK_COMMS.contains(&id)
    }) {
        return Some((
            "A panel is open",
            "Every selection also opens the chat box, which then takes the keys that follow.",
        ));
    }
    if either(&|id: &str| INTERFACE_SWITCH.contains(&id), &ui) {
        return Some((
            "A panel is open",
            "The panel and map keys stay live while a panel is open, so moving through a panel also switches it.",
        ));
    }
    None
}

/// Elite's own rebind check warns about these two (same area, groups in [`GAME_WARNS`]).
/// "Multi-crew" in our table is "Multi-Crew" in the game's, so groups are compared without case.
fn game_warns(a: &CommandInfo, b: &CommandInfo) -> bool {
    if a.area != b.area || a.group.is_empty() || b.group.is_empty() {
        return false;
    }
    GAME_WARNS.iter().any(|(area, group, others)| {
        *area == a.area
            && ((group.eq_ignore_ascii_case(&a.group)
                && others.iter().any(|o| o.eq_ignore_ascii_case(&b.group)))
                || (group.eq_ignore_ascii_case(&b.group)
                    && others.iter().any(|o| o.eq_ignore_ascii_case(&a.group))))
    })
}

/// The one situation a command is live in, in words. Only commands of the same situation are live
/// at the same time:
/// - Interface Mode: the focused panel reads its keys (VC rules.py:123-125; EI Rules:457-462);
/// - each screen of its own ([`SCREENS`]);
/// - the on-foot wheels and emote slots, live only while a wheel is up (VC rules.py:144;
///   EI Rules:488-494; MW contexts.ts:79-80);
/// - a camera the table does not know (a name with "Cam" or "Vanity", VC rules.py:144;
///   EI Rules:486-487);
/// - else the vehicle: Ship, SRV or On foot by the command's area, and a General command with no
///   screen by its name (VC rules.py:126-138; EI Rules:463-475).
///
/// Where the tools differ: VoidCompass gives a Free Camera command whose name has no "Cam" (F-stop,
/// Advanced Mode, Rotation Lock) the ship's context; EliteIntel gives it the Free Camera screen
/// (EI Rules:244-257). The screen is taken: those keys are only live in the Free Camera. And both
/// tools let any two sub-state commands share a key (VC rules.py:156-157; EI Rules:279) while
/// EliteIntel's own screens clash inside themselves (EI Rules:252-257): every screen here clashes
/// inside itself (the union).
pub(crate) fn situation(info: &CommandInfo) -> String {
    let id = info.id.as_str();
    if is_interface_mode(id) {
        return "Interface Mode (UI panels)".to_string();
    }
    if let Some((_, shown)) = SCREENS
        .iter()
        .find(|(group, _)| group.eq_ignore_ascii_case(&info.group))
    {
        return (*shown).to_string();
    }
    if id.contains("Wheel") || id.starts_with("HumanoidEmote") {
        return "On-foot wheels".to_string();
    }
    if !info.known && (id.contains("Cam") || id.starts_with("Vanity")) {
        return "Cameras".to_string();
    }
    let area = match info.area.as_str() {
        "ship" | "srv" | "on-foot" => info.area.as_str(),
        _ if id.contains("Buggy") => "srv",
        _ if id.contains("Humanoid") => "on-foot",
        _ => "ship",
    };
    match area {
        "srv" => "SRV".to_string(),
        "on-foot" => "On foot".to_string(),
        _ => "Ship".to_string(),
    }
}

/// How a pair is listed.
struct Verdict {
    kind: &'static str,
    context: String,
    why: String,
}

/// Do two commands on one control (same tap or hold) clash? `None` when they don't.
fn judge(a: &CommandInfo, b: &CommandInfo) -> Option<Verdict> {
    if let Some((context, why)) = blocking(&a.id, &b.id) {
        return Some(Verdict {
            kind: "blocking",
            context: context.to_string(),
            why: why.to_string(),
        });
    }
    if SHARED_BY_DESIGN
        .iter()
        .any(|(x, y)| same_pair(&a.id, &b.id, x, y))
    {
        return None;
    }
    // A command and its SRV twin (`<ship command>_Buggy`) are one control in two vehicles: they
    // never conflict (EI Rules:419-436; VC rules.py:165-167).
    let twin = |x: &str, y: &str| x.strip_suffix("_Buggy") == Some(y);
    if twin(&a.id, &b.id) || twin(&b.id, &a.id) {
        return None;
    }
    if OFF_THE_GAMES_SCREEN.contains(&a.id.as_str())
        || OFF_THE_GAMES_SCREEN.contains(&b.id.as_str())
    {
        return None;
    }
    let curated = CURATED
        .iter()
        .find(|(x, y, _)| same_pair(&a.id, &b.id, x, y))
        .map(|(_, _, text)| (*text).to_string());
    if game_warns(a, b) {
        return Some(Verdict {
            kind: "elite",
            context: format!("Elite warns: {} and {}", a.group, b.group),
            why: curated.unwrap_or_else(|| {
                "Elite's own rebind check warns when these two share a control.".to_string()
            }),
        });
    }
    let (sa, sb) = (situation(a), situation(b));
    if sa != sb {
        return None;
    }
    Some(Verdict {
        kind: "clash",
        context: sa,
        why: curated.unwrap_or_else(|| {
            "Both are live at the same time: pressing it does both.".to_string()
        }),
    })
}

/// `conflicts {keybinds?, devices?}` -> `{pairs:[{control, a:{command, name, area, areaName},
/// b:{...}, kind, context, why}], count, truncated}`. `kind` is "blocking", "elite" or "clash";
/// `context` is the situation both are live in, in words.
pub fn run(plugin: &mut Plugin, args: &Value) -> Result<Value, PluginError> {
    let order = plugin.order()?;
    let set = plugin.set_of(args)?;
    let all = plugin.all_commands(&set);
    let mappings = hardware::read_mappings(&plugin.schemes_dirs());
    Ok(pairs_of(&all, &order, &mappings))
}

/// One bound slot reduced to its sign.
struct Entry {
    /// Index into the command list.
    cmd: usize,
    sign: String,
    /// Held, not tapped: a tap and a hold of one control are two controls (VC rules.py:243-245).
    hold: bool,
    /// The control as words ("vJoy 1 Button 5").
    text: String,
    /// For an axis control: the sign without its half, and whether this is the whole axis.
    axis: Option<(String, bool)>,
}

/// The sign of an axis control without its half, and whether the control is the whole axis.
/// Signs have six fields: `<device>:<n>:<kind>:<id>:<direction>:<half>`.
fn axis_of(sign: &str) -> Option<(String, bool)> {
    if sign.contains('+') {
        return None;
    }
    let parts: Vec<&str> = sign.split(':').collect();
    if parts.len() != 6 || parts[2] != "axis" {
        return None;
    }
    Some((parts[..5].join(":"), parts[5].is_empty()))
}

fn control_text(cmd: &Command, slot_name: &str, order: &VjoyOrder) -> String {
    for (name, slot) in cmd.bound_slots() {
        if name == slot_name {
            return match hardware::kind_of(&slot.control.device) {
                Kind::Stick | Kind::Gamepad => offer::joy_text(&slot.control.key),
                _ => offer::slot_text(slot, order),
            };
        }
    }
    String::new()
}

fn side(info: &CommandInfo) -> Value {
    json!({
        "command": info.id,
        "name": info.name,
        "area": info.area,
        "areaName": area_shown(&info.area),
    })
}

/// The pairs for a list of commands (each with its table row).
pub fn pairs_of(all: &[(CommandInfo, Command)], order: &VjoyOrder, mappings: &Mappings) -> Value {
    let mut entries: Vec<Entry> = Vec::new();
    for (i, (_, cmd)) in all.iter().enumerate() {
        for (name, slot) in cmd.bound_slots() {
            let Some(sign) = sign_of_slot(slot, name, order, mappings) else {
                continue;
            };
            entries.push(Entry {
                cmd: i,
                text: control_text(cmd, name, order),
                axis: axis_of(&sign),
                hold: slot.hold,
                sign,
            });
        }
    }

    // Groups: the same sign and press, and the same axis (whole against its halves).
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (e, entry) in entries.iter().enumerate() {
        groups
            .entry(format!("{}|{}", entry.sign, entry.hold))
            .or_default()
            .push(e);
        if let Some((family, _)) = &entry.axis {
            groups
                .entry(format!("axis|{family}|{}", entry.hold))
                .or_default()
                .push(e);
        }
    }

    let mut seen: HashSet<(usize, usize, String, String)> = HashSet::new();
    let mut found: Vec<(usize, usize, usize, usize, Verdict)> = Vec::new();
    for members in groups.values() {
        for (n, &x) in members.iter().enumerate() {
            for &y in &members[n + 1..] {
                let (a, b) = (&entries[x], &entries[y]);
                if a.cmd == b.cmd {
                    continue;
                }
                let half_of_whole = a.sign != b.sign;
                if half_of_whole {
                    // Same axis, different signs: a conflict only when one is the whole axis.
                    let whole = |e: &Entry| e.axis.as_ref().is_some_and(|(_, w)| *w);
                    if !(whole(a) || whole(b)) {
                        continue;
                    }
                }
                let Some(mut verdict) = judge(&all[a.cmd].0, &all[b.cmd].0) else {
                    continue;
                };
                if half_of_whole {
                    verdict.why = "A whole axis and half of that same axis.".to_string();
                }
                let (lo, hi) = if a.cmd < b.cmd { (x, y) } else { (y, x) };
                let key = (
                    entries[lo].cmd,
                    entries[hi].cmd,
                    entries[lo].sign.clone(),
                    entries[hi].sign.clone(),
                );
                if seen.insert(key) {
                    found.push((entries[lo].cmd, entries[hi].cmd, lo, hi, verdict));
                }
            }
        }
    }
    // A stable order: by the first command's place, then the second's.
    found.sort_by_key(|(ca, cb, lo, hi, _)| (*ca, *cb, *lo, *hi));

    let truncated = found.len() > MAX_PAIRS;
    let mut pairs: Vec<Value> = Vec::new();
    for (ca, cb, lo, hi, verdict) in found.into_iter().take(MAX_PAIRS) {
        let control = if entries[lo].text == entries[hi].text || entries[hi].text.is_empty() {
            entries[lo].text.clone()
        } else {
            format!("{} / {}", entries[lo].text, entries[hi].text)
        };
        pairs.push(json!({
            "control": control,
            // Each side's control sign: a rebind gives a new pair key (Keep Both is remembered by it, S34).
            "signA": entries[lo].sign,
            "signB": entries[hi].sign,
            "a": side(&all[ca].0),
            "b": side(&all[cb].0),
            "kind": verdict.kind,
            "context": verdict.context,
            "why": verdict.why,
        }));
    }
    json!({
        "count": pairs.len(),
        "pairs": pairs,
        "truncated": truncated,
    })
}
