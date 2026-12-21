// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `util.with_center_calibration` / `no_center_calibration`.

use super::Curve;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

#[test]
fn calibration_is_what_python_answered() {
    let golden = golden();
    for row in golden["curves"].as_array().expect("curves") {
        let c = row["curve"].as_array().expect("curve");
        let n = |i: usize| c[i].as_i64().expect("number");
        let curve = Curve {
            low: n(0),
            center_low: n(1),
            center_high: n(2),
            high: n(3),
            with_center: c[4].as_bool().expect("flag"),
        };
        let got = curve.apply(row["raw"].as_i64().expect("raw"));
        let want = row["value"].as_f64().expect("value");
        assert!((got - want).abs() < 1e-12, "{row}: {got}");
    }
}
