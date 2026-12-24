// SPDX-License-Identifier: GPL-3.0-only

//! A central box only when the person makes one (16 S70; the user, 2026-12-24: "Gates stay one
//! per path, as in Stage 1, and can be moved. Right-clicking a Mode or Claim gate offers Make a
//! Central Box, which joins every path in that lane that passes the same gate. Right-clicking
//! the central box offers Split into Gates, which puts them back. Your choice is saved with the
//! profile's layout, and nothing combines on its own."; and on the Pause gate: "yes, add the
//! Pause central box after the Claim box"), through the window's real chart path.
//!
//! These use only `chart_json` and fail on the code that drew a central box for every gate two
//! paths pass (16 S70 before): it drew them with nothing joined, a Claim gate drawn once beside
//! a joined Mode gate, and a Pause gate drawn once for every device's paths.

use gremlin_core::flow::Place;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

use super::tests_central::{
    binding, bindings, chart_of, editor, env_with, gates, lane, only, place, row_starts, Path, SIX,
    STICK, THROTTLE,
};

fn mode_only() -> String {
    r#"
    <flow-layout>
        <central-box id="jm" mode="Default" gate="mode"/>
    </flow-layout>"#
        .to_owned()
}

fn stick_claim() -> String {
    format!(
        r#"
    <flow-layout>
        <central-box id="jc" mode="Default" gate="claim" device="{STICK}"/>
    </flow-layout>"#
    )
}

/// Six of the stick's paths and two of the throttle's in Default.
fn eight() -> Vec<Path> {
    let mut paths = SIX.to_vec();
    paths.push(Path("t1", THROTTLE, "Default", 1));
    paths.push(Path("t2", THROTTLE, "Default", 2));
    paths
}

fn kinds(b: &Value, key: &str) -> Vec<String> {
    b[key]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// Nothing joined: every path keeps its own Mode and Claim gate, and while paused its own Pause
/// gate; no gate is drawn once. Fails on the old code: it drew a Mode and a Claim gate once.
#[test]
fn with_nothing_joined_every_binding_keeps_its_own_gates() {
    let env = env_with(&eight(), "Default", "");
    let ed = editor(&env);
    let default = lane(&chart_of(&ed), "Default").clone();
    assert!(default.get("central").is_none(), "{default}");
    for b in bindings(&default) {
        assert!(b.get("through").is_none(), "{b}");
        let own = kinds(b, "gate_places");
        assert!(
            own.contains(&"mode".to_owned()) && own.contains(&"claim".to_owned()),
            "{b}"
        );
    }
    env.paused.store(true, Ordering::SeqCst);
    let default = lane(&chart_of(&ed), "Default").clone();
    assert!(default.get("central").is_none(), "{default}");
    for b in bindings(&default) {
        assert!(kinds(b, "gate_places").contains(&"pause".to_owned()), "{b}");
    }
}

/// A joined Mode gate is drawn once for the lane's paths; the Claim gates stay on their paths.
/// Fails on the old code: it also drew a Claim gate once for each device.
#[test]
fn a_joined_mode_gate_keeps_the_claim_gates_on_their_paths() {
    let env = env_with(&eight(), "Default", &mode_only());
    let ed = editor(&env);
    let default = lane(&chart_of(&ed), "Default").clone();
    let mode = only(&default, "mode");
    assert_eq!(mode["id"], "jm");
    assert_eq!(row_starts(mode).len(), 8);
    assert!(gates(&default, "claim").is_empty(), "{default}");
    for b in bindings(&default) {
        assert_eq!(kinds(b, "gate_places"), ["claim"], "{b}");
        assert_eq!(b["joinable"], json!(["claim"]), "{b}");
    }
}

/// While paused, the joined Claim gate of the stick gets a Pause gate drawn once right after it
/// for its six paths; the throttle's paths, in no Claim gate drawn once, keep their own Pause
/// gates. Fails on the old code: it drew a Pause gate once for the throttle's two paths too.
#[test]
fn paused_a_joined_claim_box_gets_its_pause_box_and_the_rest_their_own() {
    let env = env_with(&eight(), "Default", &stick_claim());
    env.paused.store(true, Ordering::SeqCst);
    let ed = editor(&env);
    let default = lane(&chart_of(&ed), "Default").clone();
    let claim = only(&default, "claim");
    let pause = only(&default, "pause");
    assert_eq!(row_starts(pause), row_starts(claim));
    assert_eq!(pause["device"], STICK);
    assert_eq!(pause["id"], "jc");
    assert_eq!(
        place(&pause["place"]),
        Place {
            x: place(&claim["place"]).x + gremlin_core::flow_layout::COLUMN,
            y: place(&claim["place"]).y
        }
    );
    assert!(gates(&default, "mode").is_empty());
    for start in ["t1", "t2"] {
        let b = binding(&default, start);
        assert!(kinds(b, "gate_places").contains(&"pause".to_owned()), "{b}");
        assert!(b.get("through").is_none(), "{b}");
    }
}
