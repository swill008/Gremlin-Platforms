// SPDX-License-Identifier: GPL-3.0-only

//! The module store's list of devices and its names (D-XI-FIXES 12, 08 S106a), and the one
//! picture path rule.

use gremlin_core::modules::ConnectedVJoy;

use super::tests::{shared_store, Rig};
use super::*;

const VJOY_ID: &str = "33333333-3333-3333-3333-333333333333";
const VJOY_2: &str = "33333333-3333-3333-3333-333333333334";
const TWIN_C: &str = "aaaaaaaa-0000-0000-0000-000000000003";

/// Two vJoy devices the driver gives one name, and a profile that remembers one by it.
struct TwoVjoys {
    /// The rest of a program, from the tests' own.
    base: Arc<LibraryStore>,
}

impl Outside for TwoVjoys {
    fn devices(&self) -> DeviceContext {
        DeviceContext {
            vjoys: [(1, VJOY_ID), (2, VJOY_2)]
                .into_iter()
                .map(|(vjoy_id, guid)| ConnectedVJoy {
                    vjoy_id,
                    guid: guid.to_owned(),
                    name: "vJoy Device".to_owned(),
                })
                .collect(),
            ..DeviceContext::default()
        }
    }
    fn live(&self) -> Vec<OutsideDevice> {
        [(1, VJOY_ID), (2, VJOY_2)]
            .into_iter()
            .map(|(vjoy_id, guid)| OutsideDevice {
                name: "vJoy Device".to_owned(),
                live: LiveDevice {
                    guid: guid.to_owned(),
                    button_count: 8,
                    hat_count: 0,
                    axis_count: 8,
                    axis_indices: Vec::new(),
                    is_virtual: true,
                    vjoy_id,
                },
            })
            .collect()
    }
    fn known_controls(&self, guid: &str, name: &str) -> Option<KnownControls> {
        self.base.outside.known_controls(guid, name)
    }
    fn profile_devices(&self) -> Vec<(String, String)> {
        vec![("vJoy Device".to_owned(), VJOY_2.to_owned())]
    }
    fn alias(&self, guid: &str, default: &str) -> String {
        self.base.outside.alias(guid, default)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.base.outside.device_name(guid, held)
    }
    fn set_alias(&self, guid: &str, name: &str) -> String {
        self.base.outside.set_alias(guid, name)
    }
    fn vjoy_allows(&self, vjoy: i64, kind: &str, number: i64) -> bool {
        self.base.outside.vjoy_allows(vjoy, kind, number)
    }
    fn world(&self) -> &dyn PackWorld {
        self.base.outside.world()
    }
    fn wire(&self) -> &dyn WireEnv {
        self.base.outside.wire()
    }
    fn code_version(&self) -> String {
        self.base.outside.code_version()
    }
    fn now_iso(&self) -> String {
        self.base.outside.now_iso()
    }
    fn moment(&self) -> Moment {
        self.base.outside.moment()
    }
}

/// Each plugged-in vJoy is one row, "vJoy N" with its id, in the list, by its id and by its
/// name. Fails on the old code: one "vJoy Device" row stood for both, and the id of either was
/// answered with "vJoy Device" (an import onto vJoy 1 made that folder).
#[test]
fn each_vjoy_is_its_own_device_by_its_number() {
    let rig = Rig::new();
    let base = shared_store(rig.modules.clone());
    let store = LibraryStore::new(
        rig.modules.clone(),
        Arc::clone(&base.host),
        Arc::new(TwoVjoys { base }),
    );
    let rows: Vec<(String, String)> = store
        .known_devices()
        .into_iter()
        .filter(|r| r.name.to_lowercase().contains("vjoy"))
        .map(|r| (r.name, r.guid))
        .collect();
    let want = [
        ("vJoy 1".to_owned(), VJOY_ID.to_owned()),
        ("vJoy 2".to_owned(), VJOY_2.to_owned()),
    ];
    assert_eq!(rows, want);
    assert_eq!(store.live_names(), want);
    for (name, guid) in want {
        let by_id = PackStore::match_known_device(&store, &name, &guid).unwrap();
        let by_name = PackStore::match_known_device(&store, &name, "").unwrap();
        assert_eq!((by_id.name, by_id.guid), (name.clone(), guid.clone()));
        assert_eq!((by_name.name, by_name.guid), (name, guid));
    }
}

/// A twin imported as new (its own folder, not plugged in, not in the profile) has its own
/// row, and the plugged-in twin is still the one its name finds. Fails on the old code: the
/// folder's id was left out, so the first twin's row swallowed it.
#[test]
fn an_unplugged_twin_with_its_own_folder_is_listed() {
    let rig = Rig::new();
    let dir = rig.modules.join("Twin stick (3)");
    std::fs::create_dir_all(&dir).unwrap();
    let id = stored_guid_key(TWIN_C);
    std::fs::write(
        dir.join("device.json"),
        serde_json::json!({"format": 1, "id": id, "name": "Twin stick"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join(MODULE_FILE),
        r#"{"kind": "control.hardware", "device": "Twin stick"}"#,
    )
    .unwrap();
    let rows = rig.store.known_devices();
    let twins: Vec<_> = rows.iter().filter(|r| r.name == "Twin stick").collect();
    assert_eq!(twins.len(), 3, "{rows:?}");
    let own = twins.iter().find(|r| r.guid == TWIN_C).expect("its row");
    assert!(own.has_file && !own.connected);
    assert_eq!(own.file_name, "Twin stick (3)");
    // Told apart from the others, which have their own numbers.
    assert_eq!(own.label, "Twin stick (3)", "{rows:?}");
    let named = PackStore::match_known_device(&rig.store, "Twin stick", "").unwrap();
    assert!(named.connected, "{named:?}");
}

/// A "%" before a letter that isn't plain ASCII is kept as it is. Fails on the old code: the
/// app's own copy of the rule cut the letter in half and panicked.
#[test]
fn a_picture_path_with_a_percent_sign_is_read_as_it_is() {
    let found = pictures::picture_path(Path::new("C:/modules/Stick"), "file:///C:/x%aé%20b.png");
    assert_eq!(found, Path::new("C:/x%aé b.png"));
}
