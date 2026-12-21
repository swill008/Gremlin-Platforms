// SPDX-License-Identifier: GPL-3.0-only

//! The one owner answers as the old program's `device_class` did (the saved answers), and as each copy
//! it replaced did (03 S90b): every kind word, every fixed id form, every fixed name form.

use super::*;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

fn class_word(class: DeviceClass) -> &'static str {
    match class {
        DeviceClass::External => "external",
        DeviceClass::InternalInput => "internal-input",
        DeviceClass::InternalOutput => "internal-output",
    }
}

/// The old program's `device_kind`, `device_class` and `CAN` for every saved row (id and name, no
/// module file), through the decision and the module layer's output-name rule.
#[test]
fn kind_class_and_can_are_what_python_answered() {
    let golden = golden();
    let live = golden["live_vjoy"].as_str().expect("live").to_owned();
    let is_live = |key: &str| key == live;
    let rows = golden["device_kinds"].as_array().expect("rows");
    assert!(rows.len() > 200);
    let actions = [
        ("library_device", Can::LibraryDevice),
        ("library_builtin", Can::LibraryBuiltin),
        ("no_hardware_limits", Can::NoHardwareLimits),
        ("key_claim", Can::KeyClaim),
        ("copy", Can::Copy),
        ("swap", Can::Swap),
        ("no_claim_needed", Can::NoClaimNeeded),
    ];
    for row in rows {
        let guid = row["guid"].as_str().unwrap_or("");
        let name = row["name"].as_str().expect("name");
        let kind = device_kind(guid, name, &is_live, &output_kind);
        assert_eq!(
            kind.map_or("", DeviceKind::slug),
            row["kind"].as_str().expect("kind"),
            "{row}"
        );
        assert_eq!(
            class_word(class_of(kind)),
            row["class"].as_str().expect("class"),
            "{row}"
        );
        for (word, action) in actions {
            assert_eq!(
                can(action, kind),
                row["can"][word].as_bool().expect("can"),
                "{word} {row}"
            );
        }
    }
}

const WORDS: [&str; 7] = [
    "",
    "keyboard",
    "osc",
    "logical_device",
    "xbox",
    "vjoy",
    "stick",
];

/// Each kind-word copy the owner replaced, kept here as it was, against the owner.
#[test]
fn kind_word_answers_match_the_copies_they_replaced() {
    for kind in WORDS {
        // library_store / viewer_owners `is_input_kind`, `is_internal_kind`.
        let input = matches!(kind, "keyboard" | "osc" | "logical_device");
        assert_eq!(is_input_kind(kind), input, "{kind}");
        // library_store `is_output_kind` (the class).
        let output = matches!(kind, "xbox" | "vjoy");
        let class = class_of(DeviceKind::from_slug(kind));
        assert_eq!(class == DeviceClass::InternalOutput, output, "{kind}");
        // module_pictures `is_input`, store_env, library_store `makes_photo`.
        let photo = !matches!(kind, "logical_device" | "vjoy" | "xbox");
        assert_eq!(can_kind(Can::DevicePhoto, kind), photo, "{kind}");
        // library_store `can_copy` (copy and swap): no kind.
        assert_eq!(
            can_kind(Can::Copy, kind),
            kind.is_empty() || kind == "stick",
            "{kind}"
        );
        assert_eq!(
            can_kind(Can::Swap, kind),
            kind.is_empty() || kind == "stick",
            "{kind}"
        );
        // module_import `keep_keys`, `no_limits`.
        assert_eq!(can_kind(Can::KeyClaim, kind), kind == "keyboard", "{kind}");
        let no_limits = kind == "keyboard" || kind == "logical_device";
        assert_eq!(can_kind(Can::NoHardwareLimits, kind), no_limits, "{kind}");
        // library_store env `module_is_built_in` by id.
        assert_eq!(can_kind(Can::LibraryBuiltin, kind), input, "{kind}");
        // viewer_owners `home_key`.
        let home = match kind {
            "logical_device" => "logical",
            "keyboard" | "osc" | "xbox" => kind,
            _ => "",
        };
        assert_eq!(home_key(kind), home, "{kind}");
        // viewer_owners `kind_display_name`, stick_swap `refused_word` names.
        let shown = match kind {
            "keyboard" => "Keyboard",
            "osc" => "OSC",
            "logical_device" => "Logical Device",
            "xbox" => "Xbox 360 Controller",
            "vjoy" => "vJoy",
            _ => "",
        };
        assert_eq!(display_name(kind), shown, "{kind}");
        // modules::device `id_key`: the fixed id of an input kind and the Xbox pad.
        let fixed = match kind {
            "keyboard" => Some(UUID_KEYBOARD),
            "osc" => Some(UUID_OSC),
            "logical_device" => Some(UUID_LOGICAL_DEVICE),
            "xbox" => Some(UUID_XBOX_TAB),
            _ => None,
        };
        assert_eq!(
            DeviceKind::from_slug(kind).and_then(DeviceKind::fixed_id),
            fixed,
            "{kind}"
        );
    }
}

const IDS: [&str; 7] = [
    UUID_KEYBOARD,
    UUID_OSC,
    UUID_LOGICAL_DEVICE,
    UUID_XBOX_TAB,
    "89d5e905-1e26-4c52-ad46-7bcc06df4c20",
    "03357ca0-a6e3-11f1-8001-444553540000",
    "",
];

/// Every form an id is written in: as is, upper case, braced, without dashes, padded.
fn forms(id: &str) -> Vec<String> {
    vec![
        id.to_owned(),
        id.to_uppercase(),
        format!("{{{id}}}"),
        id.replace('-', ""),
        format!("  {}  ", id.to_uppercase()),
    ]
}

/// Each id-list copy the owner replaced, kept here as it was, against the owner.
#[test]
fn id_answers_match_the_copies_they_replaced() {
    let same = |a: &str, b: &str| guid_key(a) == guid_key(b);
    for id in IDS {
        for form in forms(id) {
            let form = form.as_str();
            // alias_port `is_fixed_id`.
            let fixed = [UUID_KEYBOARD, UUID_OSC, UUID_LOGICAL_DEVICE, UUID_XBOX_TAB]
                .iter()
                .any(|f| same(f, form));
            assert_eq!(is_fixed_id(form), fixed, "{form:?}");
            // references `builtin_name`, library_contents `sends` (the internal inputs).
            let name = [
                (UUID_KEYBOARD, "Keyboard"),
                (UUID_OSC, "OSC"),
                (UUID_LOGICAL_DEVICE, "Logical Device"),
            ]
            .into_iter()
            .find(|(f, _)| same(f, form))
            .map(|(_, n)| n);
            assert_eq!(internal_input_name(form), name, "{form:?}");
            // gate `always_forwarded`, references `control_word` (numbered axes).
            let own = [UUID_OSC, UUID_LOGICAL_DEVICE]
                .iter()
                .any(|f| same(f, form));
            let kind = DeviceKind::of_fixed_id(form);
            assert_eq!(can(Can::NoClaimNeeded, kind), own, "{form:?}");
            assert_eq!(can(Can::NumberedAxes, kind), own, "{form:?}");
            // modules::device and fingerprint `device_kind` by id: a fixed id decides.
            let by_id = [
                (UUID_KEYBOARD, "keyboard"),
                (UUID_OSC, "osc"),
                (UUID_LOGICAL_DEVICE, "logical_device"),
                (UUID_XBOX_TAB, "xbox"),
            ]
            .into_iter()
            .find(|(f, _)| same(f, form))
            .map(|(_, k)| k);
            assert_eq!(kind.map(DeviceKind::slug), by_id, "{form:?}");
        }
    }
    // device_sounds `kept_note`: the exact id text only.
    for id in [UUID_KEYBOARD, UUID_LOGICAL_DEVICE, UUID_OSC] {
        assert!(INTERNAL_INPUTS.iter().any(|k| k.fixed_id() == Some(id)));
        let upper = id.to_uppercase();
        assert!(!INTERNAL_INPUTS
            .iter()
            .any(|k| k.fixed_id() == Some(upper.as_str())));
    }
    // gate `always_forwarded`: OSC and the Logical Device.
    let mut forwarded: Vec<_> = fixed_ids_that(Can::NoClaimNeeded).collect();
    forwarded.sort_unstable();
    let mut old = vec![UUID_OSC, UUID_LOGICAL_DEVICE];
    old.sort_unstable();
    assert_eq!(forwarded, old);
}

/// Each name copy the owner replaced (`is_internal_input_name`, library_store
/// `module_is_built_in`, the no-id step of `device_kind`).
#[test]
fn name_answers_match_the_copies_they_replaced() {
    let names = [
        "Keyboard",
        "  keyboard  ",
        "KEYBOARD",
        "OSC",
        "osc",
        "Logical Device",
        "logical   DEVICE",
        "logical_device",
        "LogicalDevice",
        "Xbox 360 Controller",
        "vJoy 1",
        "keyboard.json",
        "",
        "Stick",
    ];
    for name in names {
        let plain = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let by_name = matches!(plain.as_str(), "keyboard" | "osc" | "logical device");
        assert_eq!(
            DeviceKind::input_by_name(name).is_some(),
            by_name,
            "{name:?}"
        );
        let slug = crate::modules::plain_slug(name);
        let by_slug = matches!(slug.as_str(), "keyboard" | "osc" | "logical_device");
        assert_eq!(
            DeviceKind::input_by_slug(&slug).is_some(),
            by_slug,
            "{name:?}"
        );
    }
    assert_eq!(
        DeviceKind::input_by_name(" Logical  Device "),
        Some(DeviceKind::LogicalDevice)
    );
    assert_eq!(DeviceKind::input_by_slug("osc"), Some(DeviceKind::Osc));
}

/// The internal inputs in their listing order (the Library's and the viewers' built-ins).
#[test]
fn internal_inputs_keep_their_order() {
    let listed: Vec<_> = INTERNAL_INPUTS
        .iter()
        .map(|k| (k.fixed_id().unwrap_or_default(), k.display_name(), k.slug()))
        .collect();
    assert_eq!(
        listed,
        [
            (UUID_KEYBOARD, "Keyboard", "keyboard"),
            (UUID_OSC, "OSC", "osc"),
            (UUID_LOGICAL_DEVICE, "Logical Device", "logical_device"),
        ]
    );
    for kind in ALL_KINDS {
        assert_eq!(DeviceKind::from_slug(kind.slug()), Some(kind));
    }
}
