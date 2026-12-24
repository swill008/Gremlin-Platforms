// SPDX-License-Identifier: GPL-3.0-only

//! What is selected, in words (01 S185).

use super::*;

/// Every row the category list names has a label in the snapshot line; a row that declares
/// itself in `categories()` but not in `selected_labels()` fails here. Fails on the old code:
/// the snapshot named five fixed rows and left out Out-of-step, Response Times, Memory, Qt
/// categories and the newer rows.
#[test]
fn every_row_names_itself_in_the_selected_labels() {
    let (t, _c, _d) = make("labels");
    assert!(t.selected_labels().is_empty());
    let categories = t.categories();
    let leaves = categories
        .iter()
        .filter(|c| {
            !categories
                .iter()
                .any(|o| o.name.starts_with(&format!("{}/", c.name)))
        })
        .count();
    for category in &categories {
        assert!(t.set_category(&category.name, true));
    }
    t.set_oos(DEV, true);
    let labels = t.selected_labels();
    assert_eq!(labels.len(), leaves + 1, "{labels:?}");
    assert!(labels.contains(&"Out-of-step check (1)".to_owned()));
    assert!(labels.contains(&"Path".to_owned()));
    assert!(labels.contains(&"Response Times: Devices".to_owned()));
    assert!(labels.contains(&"Memory: Process".to_owned()));
    assert!(labels.contains(&"Qt categories: Speed".to_owned()));
    assert!(labels.contains(&"OSC Inputs".to_owned()));
}

/// The device count has both kinds: a device with settings that is not plugged in counts as
/// "not plugged in" (the status bar said "0 devices" while the snapshot said 1). An
/// Out-of-step-only device counts too; clearing every setting removes it.
#[test]
fn the_device_count_says_plugged_in_and_not() {
    let (t, _c, _d) = make("counts");
    assert_eq!(t.device_counts(&[]), DeviceCounts::default());
    t.set_device(DEV, true);
    t.set_oos(DEV + 1, true);
    t.set_tick(DEV + 2, Kind::Button, 3, true);
    assert_eq!(t.settings_devices(), vec![DEV, DEV + 1, DEV + 2]);
    let counts = t.device_counts(&[DEV, DEV + 9]);
    assert_eq!(
        counts,
        DeviceCounts {
            plugged: 1,
            unplugged: 2
        }
    );
    assert_eq!(counts.text(), "1 plugged in · 2 not plugged in");
    t.set_device(DEV, false);
    t.set_oos(DEV + 1, false);
    t.set_tick(DEV + 2, Kind::Button, 3, false);
    assert!(t.settings_devices().is_empty());
}
