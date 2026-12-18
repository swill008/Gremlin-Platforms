// SPDX-License-Identifier: GPL-3.0-only

//! 08 S138: what the last step of both exports does to a device file. On the old code `clean`
//! gave the file back as it was, so each of these fails.

use serde_json::{json, Value};

use super::*;
use crate::device_zip::tests::{Env, BRACED, LEFT};
use crate::device_zip::{build_setup, EXACT_ENTRY};

fn places() -> Places {
    Places::new(r"C:\Users\Sam", r"C:\Users\Sam\Gremlin Platforms\profiles")
}

fn json_bytes(value: &Value) -> Vec<u8> {
    let mut text = dumps_indent2(value);
    text.push('\n');
    text.into_bytes()
}

fn run_command(path: &str, arguments: &str) -> String {
    format!(
        "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"run-command\">\
         <property type=\"string\"><name>executable</name><value>{path}</value></property>\
         <property type=\"string\"><name>arguments</name><value>{arguments}</value></property>\
         </action>"
    )
}

fn jpeg_with_gps() -> Vec<u8> {
    let mut body = b"Exif\0\0SECRETGPS".to_vec();
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    out.append(&mut body);
    out.extend_from_slice(&[0xFF, 0xDA, 0, 4, 1, 0, 0x12, 0x34, 0xFF, 0xD9]);
    out
}

fn png_with_text() -> Vec<u8> {
    let chunk = |kind: &[u8; 4], body: &[u8]| {
        let mut c = (body.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(body);
        c.extend_from_slice(&[0, 0, 0, 0]);
        c
    };
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend(chunk(b"IHDR", &[0; 13]));
    out.extend(chunk(b"tEXt", b"Author\0Sam"));
    out.extend(chunk(b"IDAT", b"pixels"));
    out.extend(chunk(b"IEND", b""));
    out
}

fn pack() -> Vec<u8> {
    let head = json!({
        "format": "gremlin-device", "version": 1, "device": "Sam's stick",
        "note": r"see C:\Users\Sam\notes.txt", "madeBy": "Sam",
    });
    let module = json!({
        "name": r"C:\Users\Sam\mine",
        "label": "Sam's stick",
        "background": r"C:\Users\Sam\pics\a.png",
        "pictures": [r"file:///C:/Users/Sam/pics/b.png", "pictures/ok.png"],
    });
    let wires = json!({
        "modes": [], "tree": {},
        "actions": [run_command(
            r"C:\Users\Sam\tools\hello.exe",
            r"-l C:\Users\Sam\l.txt"
        )],
    });
    let output = json!({"device": "vJoy 1", "image": r"E:\Users\Sam\x.png"});
    PackMembers {
        members: vec![
            ("gmap.json".into(), json_bytes(&head)),
            ("module.json".into(), json_bytes(&module)),
            ("pictures/photo.jpg".into(), jpeg_with_gps()),
            ("pictures/chip.png".into(), png_with_text()),
            ("bindings/wires.json".into(), json_bytes(&wires)),
            ("bindings/outputs/vJoy 1.json".into(), json_bytes(&output)),
            ("sounds/beep.wav".into(), b"RIFF Sam".to_vec()),
            ("exact/module.json".into(), json_bytes(&module)),
            (
                "exact/device.json".into(),
                br#"{"x": "C:\\Users\\Sam"}"#.to_vec(),
            ),
        ],
    }
    .write()
    .unwrap()
}

fn text_of(pack: &PackMembers, name: &str) -> String {
    String::from_utf8(pack.get(name).unwrap().to_vec()).unwrap()
}

#[test]
fn nothing_that_names_the_user_leaves_and_free_text_stays() {
    let sent = clean(&pack(), &places()).unwrap();
    let got = PackMembers::read(&sent).unwrap();
    // The Library's exact copy stays home; the rest keeps its order.
    assert_eq!(
        got.names(),
        [
            "gmap.json",
            "module.json",
            "pictures/photo.jpg",
            "pictures/chip.png",
            "bindings/wires.json",
            "bindings/outputs/vJoy 1.json",
            "sounds/beep.wav"
        ]
    );
    // A name, a label, a note and the maker are what the user typed: they stay as they are.
    let head: Value = serde_json::from_str(&text_of(&got, "gmap.json")).unwrap();
    assert_eq!(head["note"], r"see C:\Users\Sam\notes.txt");
    assert_eq!(head["madeBy"], "Sam");
    assert_eq!(head["device"], "Sam's stick");
    let module: Value = serde_json::from_str(&text_of(&got, "module.json")).unwrap();
    assert_eq!(module["name"], r"C:\Users\Sam\mine");
    assert_eq!(module["label"], "Sam's stick");
    // A path is hidden wherever it is.
    assert_eq!(module["background"], r"<user>\pics\a.png");
    assert_eq!(module["pictures"][0], "file:///<user>/pics/b.png");
    assert_eq!(module["pictures"][1], "pictures/ok.png");
    let wires = text_of(&got, "bindings/wires.json");
    assert!(!wires.contains("Sam"), "{wires}");
    assert!(wires.contains("&lt;user"), "{wires}");
    let output = text_of(&got, "bindings/outputs/vJoy 1.json");
    assert!(output.contains(r"E:\\Users\\<user>\\x.png"), "{output}");
    // Images lose what hides in them; the sound is as it was.
    assert!(!got
        .get("pictures/photo.jpg")
        .unwrap()
        .windows(9)
        .any(|w| w == b"SECRETGPS"));
    assert!(!got
        .get("pictures/chip.png")
        .unwrap()
        .windows(3)
        .any(|w| w == b"Sam"));
    assert_eq!(got.get("sounds/beep.wav"), Some(b"RIFF Sam".as_slice()));
}

#[test]
fn cleaning_a_clean_file_gives_the_same_bytes() {
    let once = clean(&pack(), &places()).unwrap();
    assert_eq!(clean(&once, &places()).unwrap(), once);
    // Where there is nothing to hide, even the zip is the same bytes.
    let plain = PackMembers {
        members: vec![("gmap.json".into(), json_bytes(&json!({"device": "x"})))],
    }
    .write()
    .unwrap();
    assert_eq!(clean(&plain, &places()).unwrap(), plain);
    assert!(clean(b"not a zip", &places()).is_err());
}

#[test]
fn an_autosave_keeps_its_exact_copy_and_an_export_of_it_does_not() {
    let env = Env::new();
    let built = build_setup(&env, LEFT, BRACED, None, true).unwrap();
    let kept = PackMembers::read(&built.data).unwrap();
    assert!(kept.names().iter().any(|n| n.starts_with(EXACT_ENTRY)));
    let sent = PackMembers::read(&clean(&built.data, &places()).unwrap()).unwrap();
    assert!(sent.names().iter().all(|n| !n.starts_with(EXACT_ENTRY)));
    assert!(
        sent.get("module.json").is_some(),
        "the module file is still there"
    );
}
