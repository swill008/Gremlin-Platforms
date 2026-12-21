// SPDX-License-Identifier: GPL-3.0-only

//! HidHide: the control codes and the encoded lists match the old program's.

use super::*;
use std::sync::Arc;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap_or(0))
        .collect()
}

// Expected values below come from the old program's HidHide code (_encode_multi_sz,
// _decode_multi_sz, IOCTL_*), run 2026-12-11.

#[test]
fn ioctl_codes_match_python() {
    assert_eq!(IOCTL_GET_WHITELIST, 0x8001_6000);
    assert_eq!(IOCTL_SET_WHITELIST, 0x8001_6004);
    assert_eq!(IOCTL_GET_BLACKLIST, 0x8001_6008);
    assert_eq!(IOCTL_SET_BLACKLIST, 0x8001_600c);
    assert_eq!(IOCTL_GET_ACTIVE, 0x8001_6010);
    assert_eq!(IOCTL_SET_ACTIVE, 0x8001_6014);
    assert_eq!(IOCTL_GET_INVERSE, 0x8001_6018);
    assert_eq!(IOCTL_SET_INVERSE, 0x8001_601c);
    assert_eq!(IOCTL_ADD_SESSION_BLACKLIST, 0x8001_6020);
    assert_eq!(IOCTL_CLR_SESSION_BLACKLIST, 0x8001_6024);
}

#[test]
fn encode_matches_python() {
    assert_eq!(hex(&encode_multi_sz(&[])), "00000000");
    assert_eq!(hex(&encode_multi_sz(&strings(&["a"]))), "610000000000");
    assert_eq!(
        hex(&encode_multi_sz(&strings(&[
            "C:\\x\\a.exe",
            "\u{e9}\u{1F600}"
        ]))),
        "43003a005c0078005c0061002e006500780065000000e9003dd800de00000000"
    );
    assert_eq!(
        hex(&encode_multi_sz(&strings(&["", "b"]))),
        "0000620000000000"
    );
}

#[test]
fn decode_matches_python() {
    let cases: [(&str, &[&str]); 5] = [
        ("41004200000043000000", &["AB", "C"]),
        ("4100000000d800", &["A"]),
        ("410000004200", &["A", "B"]),
        ("41000000ff", &["A"]),
        ("00d8410000", &["A"]),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            decode_multi_sz(&from_hex(bytes)),
            strings(expected),
            "{bytes}"
        );
    }
    assert!(decode_multi_sz(&[]).is_empty());
}

#[test]
fn encode_then_decode_round_trips() {
    let items = strings(&["C:\\x\\a.exe", "\u{e9}\u{1F600}", "HID\\VID_1&PID_2"]);
    assert_eq!(decode_multi_sz(&encode_multi_sz(&items)), items);
}

#[test]
fn image_paths_normalise_like_python() {
    assert_eq!(
        normalise_image_path("/Device/X/a"),
        Some(ImagePath::Final("\\Device\\X\\a".into()))
    );
    assert_eq!(
        normalise_image_path("\\\\?\\C:\\a\\b.exe"),
        Some(ImagePath::Dos("C:\\a\\b.exe".into()))
    );
    assert_eq!(
        normalise_image_path("\\\\?\\Volume{1}\\a"),
        Some(ImagePath::Dos("\\\\?\\Volume{1}\\a".into()))
    );
    assert_eq!(normalise_image_path("  "), None);
}

// A driver stand-in under the real logic: lists as multi-strings, one-byte flags.
#[derive(Default)]
struct DeviceState {
    refuse_open: i32,
    fail_calls: usize,
    flags: HashMap<u32, bool>,
    lists: HashMap<u32, Vec<String>>,
    log: Vec<(u32, usize, usize)>,
}

#[derive(Clone, Default)]
struct FakeControl(Arc<Mutex<DeviceState>>);

struct FakeSession(Arc<Mutex<DeviceState>>);

impl Control for FakeControl {
    fn open(&self) -> Result<Box<dyn ControlSession>, i32> {
        let refuse = lock(&self.0).refuse_open;
        if refuse != 0 {
            return Err(refuse);
        }
        Ok(Box::new(FakeSession(self.0.clone())))
    }
    fn gremlin_exe(&self) -> String {
        "exe".into()
    }
    fn full_image_name(&self, path: &str) -> String {
        path.into()
    }
}

impl ControlSession for FakeSession {
    fn ioctl(&mut self, code: u32, input: &[u8], out_size: usize) -> Result<Vec<u8>, i32> {
        let mut dev = lock(&self.0);
        dev.log.push((code, input.len(), out_size));
        if dev.fail_calls > 0 {
            dev.fail_calls -= 1;
            return Err(122);
        }
        match code {
            IOCTL_GET_ACTIVE | IOCTL_GET_INVERSE => {
                Ok(vec![u8::from(*dev.flags.get(&code).unwrap_or(&false))])
            }
            IOCTL_SET_ACTIVE | IOCTL_SET_INVERSE => {
                dev.flags.insert(code - 4, input.first() == Some(&1));
                Ok(Vec::new())
            }
            IOCTL_GET_WHITELIST | IOCTL_GET_BLACKLIST => {
                let raw = encode_multi_sz(dev.lists.get(&code).unwrap_or(&Vec::new()));
                if out_size < raw.len() {
                    return Err(122);
                }
                Ok(raw)
            }
            IOCTL_SET_WHITELIST | IOCTL_SET_BLACKLIST => {
                dev.lists.insert(code - 4, decode_multi_sz(input));
                Ok(Vec::new())
            }
            _ => Err(1),
        }
    }
}

fn driver() -> (ControlHidHide<FakeControl>, FakeControl) {
    let control = FakeControl::default();
    (ControlHidHide::new(control.clone()), control)
}

#[test]
fn flags_read_and_write_through_the_ioctls() {
    let (hh, control) = driver();
    assert!(hh.driver_present());
    assert!(!hh.active());
    assert!(hh.set_active(true));
    assert!(hh.active());
    assert!(hh.set_inverse(true));
    assert!(hh.inverse());
    assert!(hh.set_active(false));
    assert!(!hh.active());
    let log = lock(&control.0).log.clone();
    // set_active(true) after one read: the set (1 byte in, 0 out), then the read-back.
    assert_eq!(log[1], (IOCTL_SET_ACTIVE, 1, 0));
    assert_eq!(log[2], (IOCTL_GET_ACTIVE, 0, 1));
}

#[test]
fn lists_round_trip_with_the_set_payload_python_sends() {
    let (hh, _control) = driver();
    let apps = strings(&[
        "\\Device\\HarddiskVolume3\\a.exe",
        "\\Device\\HarddiskVolume3\\b.exe",
    ]);
    let devices = strings(&["HID\\VID_046D&PID_C215\\7&1"]);
    assert!(hh.set_whitelist(&apps));
    assert!(hh.set_blacklist(&devices));
    assert_eq!(hh.whitelist(), apps);
    assert_eq!(hh.blacklist(), devices);
    assert_eq!(
        hh.read_state(),
        Some(HidHideState {
            cloak: Some(false),
            inverse: Some(false),
            apps: Some(apps),
            devices: Some(devices),
        })
    );
}

#[test]
fn list_reads_double_the_buffer_until_they_fit() {
    let (hh, control) = driver();
    let big: Vec<String> = (0..400)
        .map(|i| format!("HID\\VID_{i:04}&PID_0001\\7&1"))
        .collect();
    lock(&control.0)
        .lists
        .insert(IOCTL_GET_BLACKLIST, big.clone());
    assert_eq!(hh.blacklist(), big);
    let sizes: Vec<usize> = lock(&control.0).log.iter().map(|c| c.2).collect();
    assert!(sizes.len() > 1);
    assert_eq!(sizes[0], 4096);
    assert_eq!(sizes[1], 8192);
}

#[test]
fn a_read_that_never_succeeds_gives_up_after_six_tries() {
    let (hh, control) = driver();
    lock(&control.0).fail_calls = 100;
    assert!(hh.blacklist().is_empty());
    assert_eq!(lock(&control.0).log.len(), READ_TRIES);
    assert_eq!(hh.last_error(), "HidHide driver call failed (122).");
}

#[test]
fn open_errors_are_remembered_and_cleared() {
    let (hh, control) = driver();
    lock(&control.0).refuse_open = ERROR_ACCESS_DENIED;
    assert!(!hh.driver_present());
    assert_eq!(hh.last_open_error(), ERROR_ACCESS_DENIED);
    assert!(hh.in_use_once());
    assert!(!hh.in_use_once());
    assert!(hh.read_state().is_none());
    assert!(!hh.set_active(true));
    lock(&control.0).refuse_open = 0;
    assert!(hh.driver_present());
    assert_eq!(hh.last_open_error(), 0);
    assert!(hh.in_use_once(), "an open that works re-arms the message");
}

#[test]
fn a_failed_set_is_false_and_leaves_the_state() {
    let (hh, control) = driver();
    lock(&control.0).fail_calls = 1;
    assert!(!hh.set_active(true));
    assert!(!hh.active());
}

#[test]
fn fake_holds_state_and_records_calls() {
    let fake = FakeHidHide::new();
    assert!(fake.driver_present());
    assert!(fake.set_active(true));
    assert!(fake.set_inverse(true));
    assert!(fake.set_whitelist(&strings(&["\\Device\\a"])));
    assert!(fake.set_blacklist(&strings(&["HID\\x", "HID\\y"])));
    assert!(fake.active() && fake.inverse());
    assert_eq!(fake.whitelist(), strings(&["\\Device\\a"]));
    assert_eq!(fake.blacklist(), strings(&["HID\\x", "HID\\y"]));
    assert_eq!(
        fake.calls(),
        vec![
            "driver_present",
            "set_active(true)",
            "set_inverse(true)",
            "set_whitelist(\\Device\\a)",
            "set_blacklist(HID\\x|HID\\y)",
            "active",
            "inverse",
            "whitelist",
            "blacklist",
        ]
    );
}

#[test]
fn fake_absent_and_failing_cases() {
    let fake = FakeHidHide::new();
    fake.set_fail_writes(true);
    assert!(!fake.set_active(true));
    assert!(!fake.active());
    fake.set_fail_writes(false);
    fake.set_present(false);
    assert!(!fake.driver_present());
    assert_eq!(fake.last_open_error(), ERROR_FILE_NOT_FOUND);
    assert!(fake.read_state().is_none());
    assert!(!fake.set_blacklist(&strings(&["x"])));
    assert!(fake.blacklist().is_empty());
    fake.set_image("C:\\a.exe", "\\Device\\HarddiskVolume2\\a.exe");
    assert_eq!(
        fake.full_image_name("C:\\a.exe"),
        "\\Device\\HarddiskVolume2\\a.exe"
    );
    assert_eq!(fake.full_image_name("C:\\unknown.exe"), "");
    assert_eq!(fake.full_image_name("/Device/X/a"), "\\Device\\X\\a");
    assert!(fake.in_use_once());
    assert!(!fake.in_use_once());
}

// Expected values below come from running the old program's hidhide_driver code's helpers.
#[test]
fn instance_path_parsing_matches_python() {
    assert_eq!(
        vid_pid("HID\\VID_046D&PID_C216\\7&1"),
        (Some(1133), Some(49686))
    );
    assert_eq!(
        vid_pid("hid\\vid_28de&pid_1142\\x"),
        (Some(10462), Some(4418))
    );
    assert_eq!(vid_pid("HID\\VID_1A\\x"), (None, None));
    assert_eq!(vid_pid("HID\\VID_ZZZZ&PID_00FF"), (None, Some(255)));
    assert_eq!(vid_pid("ACPI\\FOO"), (None, None));
    assert_eq!(vid_pid(""), (None, None));
    assert_eq!(vid_pid("HID\\PID_0001&VID_0002"), (Some(2), Some(1)));
}

#[test]
fn gaming_rule_matches_python() {
    assert!(is_gaming(0x28DE, 0x1142, 0, 0));
    assert!(!is_gaming(0x28DE, 0x9999, 0, 0));
    assert!(is_gaming(1, 1, 5, 0));
    assert!(is_gaming(1, 1, 1, 4));
    assert!(is_gaming(1, 1, 1, 5));
    assert!(!is_gaming(1, 1, 1, 6));
    assert!(!is_gaming(1, 1, 2, 4));
}

#[test]
fn names_match_python() {
    assert_eq!(
        display_name("Logitech", "Extreme 3D", "d", ""),
        "Logitech Extreme 3D"
    );
    assert_eq!(display_name("Same", "Same", "d", ""), "Same");
    assert_eq!(
        display_name("", "", "", ""),
        "HID-compliant game controller"
    );
    assert_eq!(
        display_name("", "", "HID-compliant game controller", ""),
        "HID-compliant game controller"
    );
    assert_eq!(display_name("", "", "HID\\VID_1", "Dill"), "Dill");
    assert_eq!(
        display_name("  ", "", "  HID-Compliant Game Controller ", ""),
        "HID-Compliant Game Controller"
    );
    assert_eq!(
        display_name("", "", "HID\\VID_1&PID", ""),
        "HID-compliant game controller"
    );
    assert_eq!(display_name("A", "", "", ""), "A");
    assert_eq!(display_name("USB\\x", "B", "", ""), "B");
    assert_eq!(usable_name("  x "), "x");
    assert_eq!(usable_name(""), "");
    assert_eq!(usable_name("hid\\a"), "");
    assert_eq!(usable_name(" usb\\a "), "");
    assert!(looks_like_instance("USB\\a"));
    assert!(!looks_like_instance("x"));
}

#[test]
fn file_version_formats_like_python() {
    assert_eq!(format_file_version(0x0001_0015, 0x01BA_0000), "1.21.442.0");
}

struct FakeSource {
    registry: HashMap<String, String>,
    root: Option<String>,
    files: HashMap<String, String>,
}

impl VersionSource for FakeSource {
    fn registry_version(&self, key: &str) -> Option<String> {
        self.registry.get(key).cloned()
    }
    fn system_root(&self) -> Option<String> {
        self.root.clone()
    }
    fn file_version(&self, path: &str) -> String {
        self.files.get(path).cloned().unwrap_or_default()
    }
}

#[test]
fn driver_version_prefers_the_installer_then_the_file() {
    let mut src = FakeSource {
        registry: HashMap::new(),
        root: None,
        files: HashMap::from([(
            "C:\\Windows\\System32\\drivers\\HidHide.sys".to_owned(),
            "1.5.230.0".to_owned(),
        )]),
    };
    assert_eq!(driver_version(&src), "1.5.230.0");
    src.registry.insert(VERSION_KEYS[0].into(), "  ".into());
    assert_eq!(driver_version(&src), "1.5.230.0");
    src.registry
        .insert(VERSION_KEYS[1].into(), " 1.6.0 ".into());
    assert_eq!(driver_version(&src), "1.6.0");
    src.registry.insert(VERSION_KEYS[0].into(), "1.7.0".into());
    assert_eq!(driver_version(&src), "1.7.0");
    let empty = FakeSource {
        registry: HashMap::new(),
        root: Some("D:\\Win".into()),
        files: HashMap::new(),
    };
    assert_eq!(driver_version(&empty), "");
}

fn utf16_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// `str(value or "")` of the old program's `winreg.QueryValueEx`, for each registry type.
#[test]
fn registry_version_text_matches_python() {
    assert_eq!(
        registry_version_text(1, &utf16_bytes("1.5.230\0")),
        "1.5.230"
    );
    assert_eq!(registry_version_text(1, &utf16_bytes("")), "");
    assert_eq!(registry_version_text(4, &5u32.to_le_bytes()), "5");
    // A DWORD of 0 is falsy in the old program: no version, so the file version is the answer.
    assert_eq!(registry_version_text(4, &0u32.to_le_bytes()), "");
    assert_eq!(registry_version_text(11, &7u64.to_le_bytes()), "7");
    assert_eq!(
        registry_version_text(7, &utf16_bytes("1.5\0x\0\0")),
        "['1.5', 'x']"
    );
    assert_eq!(registry_version_text(7, &utf16_bytes("\0")), "");
    assert_eq!(registry_version_text(3, b"1.5"), "b'1.5'");
    assert_eq!(registry_version_text(3, b""), "");
}

#[test]
fn driver_version_takes_a_non_text_installer_value_like_python() {
    let reg_dword = registry_version_text(4, &9u32.to_le_bytes());
    let src = FakeSource {
        registry: HashMap::from([(VERSION_KEYS[0].to_owned(), reg_dword)]),
        root: None,
        files: HashMap::from([(
            "C:\\Windows\\System32\\drivers\\HidHide.sys".to_owned(),
            "1.4.181.0".to_owned(),
        )]),
    };
    assert_eq!(driver_version(&src), "9");
    // A zero DWORD is skipped and the next key, then the file, answers.
    let zero = registry_version_text(4, &0u32.to_le_bytes());
    let src = FakeSource {
        registry: HashMap::from([
            (VERSION_KEYS[0].to_owned(), zero),
            (VERSION_KEYS[1].to_owned(), " 2.0 ".to_owned()),
        ]),
        root: None,
        files: HashMap::new(),
    };
    assert_eq!(driver_version(&src), "2.0");
}

#[derive(Default)]
struct FakeSys {
    order: Vec<String>,
    probes: HashMap<String, HidProbe>,
    descriptions: HashMap<String, String>,
    containers: HashMap<String, String>,
    parents: HashMap<String, String>,
}

impl FakeSys {
    fn add(&mut self, instance: &str, probe: Option<HidProbe>, container: &str, parent: &str) {
        self.order.push(instance.to_owned());
        if let Some(p) = probe {
            self.probes.insert(instance.to_owned(), p);
        }
        self.containers
            .insert(instance.to_owned(), container.to_owned());
        self.parents.insert(instance.to_owned(), parent.to_owned());
    }
}

impl HidSystem for FakeSys {
    fn class_instances(&self) -> Vec<String> {
        self.order.clone()
    }
    fn probe(&self, instance: &str) -> Option<HidProbe> {
        self.probes.get(instance).cloned()
    }
    fn description(&self, instance: &str) -> String {
        self.descriptions.get(instance).cloned().unwrap_or_default()
    }
    fn container_id(&self, instance: &str) -> String {
        self.containers
            .get(instance)
            .cloned()
            .unwrap_or_else(|| GUID_NULL.to_owned())
    }
    fn parent_instance(&self, instance: &str) -> String {
        self.parents.get(instance).cloned().unwrap_or_default()
    }
}

fn opened(vid: u16, pid: u16, page: u16, usage: u16, vendor: &str, product: &str) -> HidProbe {
    HidProbe {
        opened: true,
        vid: Some(vid),
        pid: Some(pid),
        usage_page: page,
        usage,
        vendor: vendor.into(),
        product: product.into(),
        ..HidProbe::default()
    }
}

const C1: &str = "11111111-1111-1111-1111-111111111111";
const C2: &str = "22222222-2222-2222-2222-222222222222";

#[test]
fn collections_of_one_device_share_a_row() {
    let usb = "USB\\VID_046D&PID_C216\\1";
    let joy = "HID\\VID_046D&PID_C216&IG_00\\a";
    let ctl = "HID\\VID_046D&PID_C216&IG_01\\b";
    let mut sys = FakeSys::default();
    sys.add(usb, None, C1, "USB\\ROOT_HUB\\0");
    sys.add("USB\\ROOT_HUB\\0", None, C2, "");
    sys.add(
        joy,
        Some(opened(0x046D, 0xC216, 1, 4, "Logitech", "Extreme 3D")),
        C1,
        usb,
    );
    sys.add(
        ctl,
        Some(opened(0x046D, 0xC216, 0x0C, 1, "", "Consumer")),
        C1,
        usb,
    );
    // Not walked: starts with USB (the usb entry above), and one with no HID link.
    sys.add("HID\\VID_0001&PID_0002\\z", None, C2, "");
    let mut cache = NameCache::new();
    let all = list_hid_devices(&sys, false, &mut cache);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].instance_id, joy);
    assert_eq!(all[0].instance_ids, vec![joy.to_owned(), ctl.to_owned()]);
    assert_eq!(all[0].gaming_ids, Some(vec![joy.to_owned()]));
    assert_eq!(all[0].name, "Logitech Extreme 3D");
    assert!(all[0].gaming && all[0].can_hide && !all[0].open_denied);
    assert_eq!(group_key(&sys, joy), "base:USB\\VID_046D&PID_C216\\1");
    // The names it saw are remembered for a refused walk later.
    assert_eq!(cached_name(&cache, joy), "Logitech Extreme 3D");
    let gaming = list_hid_devices(&sys, true, &mut cache);
    assert_eq!(gaming.len(), 1);
    assert_eq!(gaming[0].instance_ids, vec![joy.to_owned()]);
    assert_eq!(gaming_only_rows(&all), gaming);
}

#[test]
fn refused_devices_stay_listed_with_the_remembered_name() {
    let inst = "HID\\VID_0738&PID_2221\\q";
    let mut sys = FakeSys::default();
    // No container id: the device stands alone.
    sys.add(
        inst,
        Some(HidProbe {
            denied: true,
            ..HidProbe::default()
        }),
        GUID_NULL,
        "",
    );
    sys.add(
        "HID\\VID_1234&PID_0001\\r",
        Some(opened(0x1234, 1, 0x0C, 1, "X", "Y")),
        GUID_NULL,
        "",
    );
    let mut cache = NameCache::new();
    cache.insert(inst.to_uppercase(), "Saitek Pedals".into());
    let gaming = list_hid_devices(&sys, true, &mut cache);
    assert_eq!(gaming.len(), 1);
    assert_eq!(gaming[0].name, "Saitek Pedals");
    assert!(gaming[0].open_denied && !gaming[0].gaming);
    assert_eq!(gaming[0].gaming_ids, Some(vec![inst.to_owned()]));
    assert_eq!(group_key(&sys, inst), format!("id:{}", inst.to_uppercase()));
}

#[test]
fn generic_names_come_from_the_cache_and_longer_names_win() {
    let a = "HID\\VID_0001&PID_0001\\a";
    let b = "HID\\VID_0001&PID_0001\\b";
    let mut sys = FakeSys::default();
    sys.add(a, Some(opened(1, 1, 1, 4, "", "")), C1, "");
    sys.add(b, Some(opened(1, 1, 1, 4, "Acme", "Stick")), C1, "");
    let mut cache = NameCache::new();
    cache.insert(a.to_uppercase(), "Cached Name".into());
    let rows = list_hid_devices(&sys, false, &mut cache);
    // Both collections have the same container but no parent: they stand as the
    // instance itself is the base, so two rows.
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].name, "Cached Name");
    assert_eq!(rows[1].name, "Acme Stick");
    // The second row's name was remembered for next time.
    assert_eq!(cached_name(&cache, b), "Acme Stick");
}

#[test]
fn container_walk_stops_at_the_limit_and_at_the_system_container() {
    let mut sys = FakeSys::default();
    for i in 0..20 {
        sys.add(&format!("N{i}"), None, C1, &format!("N{}", i + 1));
    }
    assert_eq!(base_container_path(&sys, "N0"), "N12");
    sys.add("S", None, GUID_CONTAINER_ID_SYSTEM, "P");
    assert_eq!(base_container_path(&sys, "S"), "");
}

#[test]
fn fake_driver_lists_versions_and_session_devices() {
    let fake = FakeHidHide::new();
    let row = HidDevice {
        instance_id: "a".into(),
        instance_ids: vec!["a".into(), "b".into()],
        gaming_ids: Some(vec!["b".into()]),
        name: "N".into(),
        can_hide: true,
        photo: String::new(),
        gaming: true,
        open_denied: false,
    };
    fake.set_hid_devices(vec![row.clone()]);
    assert_eq!(fake.list_hid_devices(false), vec![row]);
    assert_eq!(fake.list_hid_devices(true)[0].instance_ids, vec!["b"]);
    fake.set_driver_version("1.5.0");
    assert_eq!(fake.driver_version(), "1.5.0");
    assert!(fake.add_session_blacklist(&strings(&["x", "y"])));
    assert_eq!(fake.session_blacklist(), strings(&["x", "y"]));
    assert!(fake.clear_session_blacklist());
    assert!(fake.session_blacklist().is_empty());
}

#[test]
fn session_blacklist_uses_its_ioctls_and_an_absent_walk_is_empty() {
    let (hh, control) = driver();
    // The stand-in answers error 1 for codes it does not know.
    assert!(!hh.add_session_blacklist(&strings(&["x"])));
    assert!(!hh.clear_session_blacklist());
    let log = lock(&control.0).log.clone();
    assert_eq!(log[0].0, IOCTL_ADD_SESSION_BLACKLIST);
    assert_eq!(log[0].1, encode_multi_sz(&strings(&["x"])).len());
    assert_eq!(log[1], (IOCTL_CLR_SESSION_BLACKLIST, 0, 0));
    assert!(hh.list_hid_devices(true).is_empty());
    assert_eq!(hh.driver_version(), "");
}

// --- the trace tap (texts of the old program's `_tap`) ---

fn traced() -> (ControlHidHide<FakeControl>, FakeControl, Tracer) {
    use gremlin_core::clock::VirtualClock;
    use std::time::{Duration, UNIX_EPOCH};
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock), None);
    tracer.set_enabled(true);
    tracer.set_hidhide(true);
    let control = FakeControl::default();
    (
        ControlHidHide::new(control.clone()).with_tracer(tracer.clone()),
        control,
        tracer,
    )
}

fn hidhide_lines(tracer: &Tracer) -> Vec<(String, bool)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.control == "HidHide")
        .map(|l| (l.detail, l.warning))
        .collect()
}

#[test]
fn calls_write_the_python_trace_lines() {
    let (hh, _control, tracer) = traced();
    assert!(hh.driver_present());
    hh.active();
    assert!(hh.set_active(true));
    assert!(hh.set_inverse(true));
    hh.inverse();
    assert!(hh.set_blacklist(&strings(&["a", "b", "c", "d"])));
    assert!(hh.set_whitelist(&strings(&["C:\\x\\one.exe", "/y/two.exe"])));
    hh.blacklist();
    hh.whitelist();
    let ok = |t: &str| (t.to_owned(), false);
    assert_eq!(
        hidhide_lines(&tracer),
        vec![
            ok("is HidHide there? \u{2192} ok"),
            ok("read cloak \u{2192} ok: off"),
            ok("set cloak on \u{2192} ok"),
            ok("set mode Block list \u{2192} ok"),
            ok("read mode \u{2192} ok: Block list"),
            ok("set device list 4 devices: a, b, c +1 \u{2192} ok"),
            ok("set app list 2 apps: one.exe, two.exe \u{2192} ok"),
            ok("read device list \u{2192} ok: 4 devices: a, b, c +1"),
            ok("read app list \u{2192} ok: 2 apps: one.exe, two.exe"),
        ]
    );
}

#[test]
fn failures_are_warnings_with_python_words() {
    let (hh, control, tracer) = traced();
    lock(&control.0).refuse_open = ERROR_FILE_NOT_FOUND;
    assert!(!hh.driver_present());
    // In use: the first is said, the repeats stay silent until an open works.
    lock(&control.0).refuse_open = ERROR_ACCESS_DENIED;
    hh.active();
    hh.active();
    lock(&control.0).refuse_open = 1314;
    hh.set_active(true);
    lock(&control.0).refuse_open = 0;
    lock(&control.0).fail_calls = 6;
    hh.blacklist();
    let w = |t: &str| (t.to_owned(), true);
    assert_eq!(
        hidhide_lines(&tracer),
        vec![
            w("is HidHide there? \u{2192} not installed"),
            w("read cloak \u{2192} in use by another program (HidHide window open)"),
            w("set cloak on \u{2192} failed: could not open HidHide (error 1314)"),
            w("read device list \u{2192} failed: HidHide driver call failed (122)."),
        ]
    );
}

#[test]
fn quiet_reads_write_nothing_and_marks_are_taken_once() {
    let (hh, _control, tracer) = traced();
    assert!(hh.set_active(true));
    assert!(hh.set_blacklist(&strings(&["a"])));
    assert!(hh.read_state().is_some());
    {
        let _q = quiet();
        assert!(hh.set_inverse(true));
        hh.active();
    }
    // The read-back inside set_active is quiet: one line for the set, none for the read.
    assert_eq!(hidhide_lines(&tracer).len(), 2);
    let marks = hh.take_program_marks();
    assert_eq!(marks.get("cloak"), Some(&Mark::Flag(true)));
    assert_eq!(marks.get("devices"), Some(&Mark::List(strings(&["a"]))));
    assert!(!marks.contains_key("inverse"));
    assert!(hh.take_program_marks().is_empty());
}

#[test]
fn nothing_is_written_unless_tracing_and_the_row_are_on() {
    let (hh, _control, tracer) = traced();
    tracer.set_hidhide(false);
    hh.active();
    assert!(hidhide_lines(&tracer).is_empty());
    tracer.set_hidhide(true);
    tracer.set_enabled(false);
    hh.active();
    assert!(hidhide_lines(&tracer).is_empty());
}
