// SPDX-License-Identifier: GPL-3.0-only

//! The one match of a device the user or a call names (13 S124, S143, S162): by its id (any
//! case, braces or not) first, else by a shown name compared by the naming rule (02 S151:
//! ends trimmed, runs of white space one space, case ignored). `window.open`, the Binding
//! Flow Editor's `show_control`, `devices.info` and the device export all ask this one function;
//! none compares device names its own way.

use crate::naming::clean_lower;
use crate::profile_model::normalize_uuid;

/// A device the match chooses from: its id and every name it answers to (its shown name, its
/// label).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub guid: String,
    pub names: Vec<String>,
}

impl Candidate {
    pub fn new(guid: &str, names: &[&str]) -> Self {
        Self {
            guid: guid.to_owned(),
            names: names.iter().map(|n| (*n).to_owned()).collect(),
        }
    }
}

/// What the match found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The one device's id, as the candidate spells it.
    One(String),
    /// No device has that id or name.
    Missing,
    /// Several devices share the shown name: their ids.
    Several(Vec<String>),
}

/// The device `asked` names: an id of a candidate, else the candidates whose name is `asked`
/// by the naming rule.
pub fn find(candidates: &[Candidate], asked: &str) -> Found {
    let id = normalize_uuid(asked);
    if let Some(c) = candidates.iter().find(|c| normalize_uuid(&c.guid) == id) {
        return Found::One(c.guid.clone());
    }
    let want = clean_lower(asked);
    if want.is_empty() {
        return Found::Missing;
    }
    let mut hits: Vec<String> = Vec::new();
    for c in candidates {
        if c.names.iter().any(|n| clean_lower(n) == want) && !hits.contains(&c.guid) {
            hits.push(c.guid.clone());
        }
    }
    match hits.len() {
        0 => Found::Missing,
        1 => Found::One(hits.remove(0)),
        _ => Found::Several(hits),
    }
}

/// The text is an id (a uuid in any case, braces or not), not a name.
pub fn is_id(text: &str) -> bool {
    let id = normalize_uuid(text);
    id.len() == 36 && id.matches('-').count() == 4
}

/// The sentence a call answers with when the match did not find one device: `not_found` for a
/// missing device, `bad_args` for a shared name. `None` for a found one.
pub fn refusal(found: &Found, asked: &str) -> Option<(String, &'static str)> {
    match found {
        Found::One(_) => None,
        Found::Missing => Some((
            format!("No device called '{asked}'. devices lists them."),
            "not_found",
        )),
        Found::Several(ids) => Some((
            format!(
                "Several devices are called '{asked}': {}. Use one of these ids.",
                ids.join(", ")
            ),
            "bad_args",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVO: &str = "11111111-2222-3333-4444-555555555555";
    const NXT: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

    fn list() -> Vec<Candidate> {
        vec![
            Candidate::new(EVO, &["VKBsim Gladiator EVO OT L"]),
            // The program shows this stick's name with two spaces.
            Candidate::new(NXT, &["VKBSim NXT  SEM THQ FSM.GA", "Left throttle"]),
        ]
    }

    /// Fails on the old code: a name was compared as the card spelled it, so the one-space
    /// name `devices` gives never matched the two-space shown name.
    #[test]
    fn a_name_with_two_spaces_matches_the_name_with_one_in_any_case() {
        for asked in [
            "VKBSim NXT  SEM THQ FSM.GA",
            "VKBSim NXT SEM THQ FSM.GA",
            "vkbsim nxt sem thq fsm.ga",
            "  VKBSIM NXT   SEM THQ FSM.GA ",
            "left throttle",
        ] {
            assert_eq!(find(&list(), asked), Found::One(NXT.to_owned()), "{asked}");
        }
    }

    #[test]
    fn an_id_matches_in_any_case_with_or_without_braces() {
        let upper = format!("{{{}}}", EVO.to_uppercase());
        assert_eq!(find(&list(), &upper), Found::One(EVO.to_owned()));
        assert_eq!(
            find(&list(), &EVO.to_uppercase()),
            Found::One(EVO.to_owned())
        );
    }

    /// Fails on the old code: a device that is not there was `not_ready`, never `not_found`.
    #[test]
    fn a_missing_device_is_not_found_and_its_sentence_names_it() {
        let found = find(&list(), "No Such Stick");
        assert_eq!(found, Found::Missing);
        let (text, code) = refusal(&found, "No Such Stick").unwrap();
        assert_eq!(code, "not_found");
        assert!(text.contains("No Such Stick"), "{text}");
        assert_eq!(find(&list(), ""), Found::Missing);
    }

    #[test]
    fn a_shared_name_is_bad_args_naming_the_ids() {
        let mut rows = list();
        rows.push(Candidate::new(
            "99999999-0000-0000-0000-000000000000",
            &["vkbsim  gladiator evo ot l"],
        ));
        let found = find(&rows, "VKBsim Gladiator EVO OT L");
        let (text, code) = refusal(&found, "VKBsim Gladiator EVO OT L").unwrap();
        assert_eq!(code, "bad_args");
        assert!(text.contains(EVO) && text.contains("99999999"), "{text}");
        // Its id still names one.
        assert_eq!(find(&rows, EVO), Found::One(EVO.to_owned()));
    }
}
