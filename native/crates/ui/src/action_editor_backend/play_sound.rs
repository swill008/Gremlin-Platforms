// SPDX-License-Identifier: GPL-3.0-only

//! Play Sound's own backend call (03 S152, 05 S183): `keep_sound` copies the chosen sound into
//! the `sounds` folder of the device whose input the editor sits on (through
//! [`EditorWorld::keep_sound`]) and answers the path text the action then holds. The editor
//! model writes that path through its own setter, so it is one Undo step as a typed path was.

use std::path::Path;

use serde_json::{json, Value};

use gremlin_core::action_write::py_uuid;
use gremlin_core::file_refs::Kept;
use gremlin_core::profile_model::library_ops::ItemRef;

use crate::action_editor_host::PyError;
use crate::profile_qml::with_open;

use super::{arg_str, CallCx, TagCalls};

/// Play Sound's calls.
pub struct PlaySoundCalls;

/// The id of the device the editor's input belongs to: a stick, the Keyboard, OSC or the
/// Logical Device, lower case with dashes. None: the input is gone.
fn device_of(cx: &CallCx<'_>) -> Option<String> {
    with_open(cx.port(), |m| match &cx.record.at.item {
        ItemRef::Input(key) => py_uuid(&key.device_id),
        ItemRef::Draft(draft) => m.draft(*draft).and_then(|d| py_uuid(&d.item().device_id)),
    })
    .flatten()
}

impl TagCalls for PlaySoundCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        if name != "keep_sound" {
            return None;
        }
        Some(arg_str(args, 0).map(|source| {
            let Some(device) = device_of(cx) else {
                return json!({"error": "This sound's input is gone, so nothing was changed."});
            };
            match cx.world().keep_sound(&device, Path::new(source)) {
                Ok(file) => json!({"path": Kept { device, file }.path()}),
                Err(error) => json!({"error": error}),
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use gremlin_core::profile_model::{InputKey, LoadContext, ProfileModel};

    use super::super::tests::FakeWorld;
    use super::super::*;
    use crate::profile_qml::fake::FakePort;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn profile(device: &str) -> String {
        let prop = |name: &str, kind: &str, value: &str| {
            format!(
                "<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>"
            )
        };
        format!(
            "<profile version=\"16\"><inputs><input><device-id>{device}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <action-configuration><root-action>r</root-action><behavior>button</behavior>\
             </action-configuration></input></inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library>\
             <action id=\"a\" type=\"play-sound\">{}{}{}</action>\
             <action id=\"r\" type=\"root\"><actions><action-id>a</action-id></actions>{}</action>\
             </library><modes><mode>Default</mode></modes></profile>",
            prop("filename", "string", ""),
            prop("volume", "int", "50"),
            prop("activation-mode", "string", "press"),
            prop("activation-mode", "string", "disallowed"),
        )
    }

    /// The editor of the Play Sound action, and the world's notes.
    fn open(device: &str) -> (Arc<FakePort>, RustEditorBackend, Handle) {
        let model = ProfileModel::load(&profile(device), None, &LoadContext::default()).unwrap();
        let port = Arc::new(FakePort::new(Some(model)));
        let world = Arc::new(FakeWorld {
            port: Arc::clone(&port),
            facts: json!({}),
            trace_on: Mutex::new(false),
        });
        let backend = RustEditorBackend::new(port.clone(), world);
        let at = with_open(&*port, |m| {
            let input = m.inputs().next().unwrap();
            BindingAt {
                item: ItemRef::Input(InputKey::of(input)),
                root: "r".to_owned(),
            }
        })
        .unwrap();
        let node = (0..backend.tree(&at).tree().nodes().len())
            .find(|n| {
                let h = backend.open_editor(&at, *n, 0).unwrap();
                backend.record(h).unwrap().tag == "play-sound"
            })
            .unwrap();
        let handle = backend.open_editor(&at, node, 0).unwrap();
        (port, backend, handle)
    }

    /// The chosen sound is kept for the device the input belongs to, whichever kind it is,
    /// and the action's path names that device by its id.
    #[test]
    fn a_sound_is_kept_for_the_device_of_the_input() {
        for device in [
            STICK,
            gremlin_core::event::UUID_KEYBOARD,
            gremlin_core::event::UUID_LOGICAL_DEVICE,
            gremlin_core::modules::UUID_OSC,
        ] {
            let (port, backend, handle) = open(device);
            let answer = backend
                .call(handle, "keep_sound", vec![json!("C:\\Sounds\\beep.wav")])
                .unwrap();
            assert_eq!(
                answer["path"],
                json!(format!("<device {device}>\\sounds\\beep.wav")),
                "{answer}"
            );
            let notes = port.take();
            let want = format!("keep_sound:{device}|C:\\Sounds\\beep.wav");
            assert!(notes.contains(&want), "{notes:?}");
        }
    }

    /// 05 S183: the box is read-only and shows the file's name; Select File keeps the sound;
    /// a kept sound has its line under the box. Fails on the old editor, whose box was typed
    /// into and held the path.
    #[test]
    fn the_editor_page_shows_the_name_and_keeps_the_chosen_sound() {
        let qml = include_str!("../../../../../action_plugins/play_sound/PlaySoundAction.qml");
        assert!(qml.contains("text: action.soundShown"));
        assert!(qml.contains("readOnly: true"));
        assert!(qml.contains("action.keepSound(selectedFile.toString())"));
        assert!(qml.contains("text: action.soundNote"));
        assert!(qml.contains("*.flac"));
        assert!(!qml.contains("onTextChanged"));
        assert!(!qml.contains("toLocalPath"));
    }
}
