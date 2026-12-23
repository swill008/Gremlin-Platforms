// SPDX-License-Identifier: GPL-3.0-only

//! The Running now file (01 S254): what the program is doing as the zip is made, put together
//! from the read-only calls that already exist. The program's side (the ui backend) reads each
//! call and hands over a [`RunningSection`]; this file owns the list of sections, their order,
//! and which part must be selected for a section's details to be in full.

use gremlin_core::doctor::Scope;

/// The file's name in the zip.
pub const FILE_NAME: &str = "running-now.txt";

/// Which part a section's full text needs (01 S236: profile, settings and network details are
/// in full only when that part is selected; the Health findings and the open profile's name
/// and path in the State section are profile details, S254).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Nothing,
    Profile,
    Settings,
}

/// The sections, in the file's order: (id, heading, what its full text needs).
pub const SECTIONS: [(&str, &str, Needs); 10] = [
    ("state", "State", Needs::Profile),
    ("threads", "Threads and the input queue", Needs::Nothing),
    ("stacks", "Stack sample of every thread", Needs::Nothing),
    ("memory", "Memory", Needs::Nothing),
    ("health", "Health findings", Needs::Profile),
    ("last-run", "Last run and the crash list", Needs::Nothing),
    ("hidhide", "HidHide", Needs::Settings),
    ("screens", "Screens", Needs::Nothing),
    ("plugins", "Plugins and scripts", Needs::Profile),
    ("osc", "OSC check", Needs::Settings),
];

/// One section as the program read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningSection {
    /// One of [`SECTIONS`]' ids.
    pub id: &'static str,
    /// The call's answer as text, or why it couldn't be read.
    pub full: Result<String, String>,
    /// What is shown when the part the section needs isn't selected: counts only.
    pub short: String,
}

/// The file's text. A section the program didn't give says so; one whose part isn't selected
/// shows its counts and says which part is missing.
pub fn build(sections: &[RunningSection], scope: Scope) -> String {
    let mut out = String::from("Running now (read when the zip was made)\n");
    for (id, heading, needs) in SECTIONS {
        out.push_str(&format!("\n== {heading} ==\n"));
        let Some(section) = sections.iter().find(|s| s.id == id) else {
            out.push_str("Not read.\n");
            continue;
        };
        let missing = match needs {
            Needs::Nothing => None,
            Needs::Profile => (!scope.profile).then_some("The open profile"),
            Needs::Settings => (!scope.settings).then_some("Settings"),
        };
        match (&section.full, missing) {
            (Err(why), _) => out.push_str(&format!("Couldn't be read: {why}\n")),
            (Ok(_), Some(part)) => {
                out.push_str(section.short.trim_end());
                out.push_str(&format!(
                    "\n(Details left out: \"{part}\" isn't selected.)\n"
                ));
            }
            (Ok(text), None) => {
                out.push_str(text.trim_end());
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 01 S236, S254: the Health findings name the open profile's devices, inputs and actions,
    /// so the file gives their count only when The open profile isn't selected. Fails on the
    /// old code: the section needed nothing, so every finding was written in full.
    #[test]
    fn the_health_findings_are_counts_only_without_the_open_profile() {
        let health = RunningSection {
            id: "health",
            full: Ok(
                "1 binding\nT.16000M / Default / Button 3 (Remap): unbound: no action\n".into(),
            ),
            short: "1 binding with findings".into(),
        };
        let sections = [health];
        let off = Scope {
            profile: false,
            settings: true,
        };
        let text = build(&sections, off);
        assert!(
            text.contains("== Health findings ==\n1 binding with findings"),
            "{text}"
        );
        assert!(
            text.contains("\"The open profile\" isn't selected"),
            "{text}"
        );
        assert!(
            !text.contains("T.16000M") && !text.contains("Button 3"),
            "{text}"
        );
        let on = Scope {
            profile: true,
            settings: false,
        };
        let text = build(&sections, on);
        assert!(
            text.contains("T.16000M / Default / Button 3 (Remap)"),
            "{text}"
        );
        assert!(!text.contains("Details left out"), "{text}");
    }

    /// 01 S254 (the user's answer 2 a): the open profile's name and path in the State section
    /// are profile details, so without The open profile selected the section says only that a
    /// profile is open and whether it is running. Fails on the old code: the State section
    /// needed nothing, so the name and path were always written.
    #[test]
    fn the_state_section_gives_no_profile_name_or_path_without_the_open_profile() {
        let state = RunningSection {
            id: "state",
            full: Ok(
                "{\"profile\": \"C:\\\\Profiles\\\\Hornet.xml\", \"profile_name\": \"Hornet.xml\"}"
                    .into(),
            ),
            short: "A profile is open; it isn't running.".into(),
        };
        let sections = [state];
        let off = Scope {
            profile: false,
            settings: true,
        };
        let text = build(&sections, off);
        assert!(
            text.contains("== State ==\nA profile is open; it isn't running.\n"),
            "{text}"
        );
        assert!(
            text.contains("\"The open profile\" isn't selected"),
            "{text}"
        );
        assert!(!text.contains("Hornet"), "{text}");
        let text = build(&sections, Scope::FULL);
        assert!(text.contains("Hornet.xml"), "{text}");
        assert!(!text.contains("Details left out"), "{text}");
    }
}
