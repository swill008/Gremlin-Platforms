// SPDX-License-Identifier: GPL-3.0-only

//! The pipe's access list as Windows holds it: read back from the pipe instance
//! (GetSecurityInfo), not only the SDDL text we asked for. The Rust twin of the
//! DACL tests in test/unit/test_pipe_wire.py.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions"
)]

use gremlin_os_win::pipe::{canonical_sid, current_user_sid, new_nonce, Listener};

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

/// (type, rights, sid) of each ACE in a `D:P(...)` string.
fn aces(sddl: &str) -> Vec<(String, String, String)> {
    assert!(sddl.starts_with("D:P"), "not a protected DACL: {sddl}");
    sddl.split('(')
        .skip(1)
        .map(|ace| {
            let parts: Vec<&str> = ace.trim_end_matches(')').split(';').collect();
            assert_eq!(parts.len(), 6, "bad ACE {ace} in {sddl}");
            (
                parts[0].to_owned(),
                parts[2].to_owned(),
                parts[5].to_owned(),
            )
        })
        .collect()
}

fn listener(allow_admins: bool) -> Listener {
    let name = format!("gremlin-sec-rs-test-{}", &new_nonce().unwrap()[..16]);
    Listener::new(&name, KEY, "control", allow_admins).unwrap()
}

#[test]
fn dacl_current_user_only() {
    let found = aces(&listener(false).dacl_sddl().unwrap());
    assert_eq!(found.len(), 1, "{found:?}");
    let (kind, rights, sid) = &found[0];
    assert_eq!(kind, "A");
    assert!(rights == "GA" || rights == "FA", "{rights}");
    assert_eq!(canonical_sid(sid).unwrap(), current_user_sid().unwrap());
}

#[test]
fn dacl_allow_admins() {
    let found = aces(&listener(true).dacl_sddl().unwrap());
    let mut sids: Vec<String> = found.iter().map(|a| canonical_sid(&a.2).unwrap()).collect();
    sids.sort();
    let mut want = vec![current_user_sid().unwrap(), canonical_sid("BA").unwrap()];
    want.sort();
    assert_eq!(sids, want, "{found:?}");
    assert!(found
        .iter()
        .all(|(kind, rights, _)| kind == "A" && (rights == "GA" || rights == "FA")));
}

#[test]
fn canonical_sid_aliases() {
    assert_eq!(canonical_sid("BA").unwrap(), "S-1-5-32-544");
    assert_eq!(canonical_sid("SY").unwrap(), "S-1-5-18");
    let me = current_user_sid().unwrap();
    assert_eq!(canonical_sid(&me).unwrap(), me);
    assert!(canonical_sid("LA").unwrap().ends_with("-500"));
    assert!(canonical_sid("not a sid").is_err());
}
