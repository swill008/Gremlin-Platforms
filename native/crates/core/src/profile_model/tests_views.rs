// SPDX-License-Identifier: GPL-3.0-only

//! The editor's views in the model (16 S55, D-16-VIEWS, 94 a): read from the file, kept outside
//! the document (so the compared text never holds them and a change to them never marks the
//! profile changed), and written at the next Save. `a_save_keeps_the_files_views` uses only calls
//! the old code has and fails there: the reader dropped `<views>`, so a Save lost them. The
//! others use `ProfileModel::views`/`set_views`/`file_text`, which did not exist.

use super::*;
use crate::flow::{Hidden, ViewKind, ViewRecord, Views};

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

/// Button 1 (Default) → Smart Toggle.
const PROFILE: &str = r#"<profile version="17"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><inputs><input>
<device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type>
<mode>Default</mode><input-id>1</input-id>
<binding id="s1"><behavior>button</behavior><connect id="c1" to="b1"/></binding></input></inputs>
<library><action id="b1" type="smart-toggle"/></library>
<modes><mode>Default</mode></modes></profile>"#;

const VIEWS: &str = r#"<views current="1"><view kind="overview" zoom="100" x="0" y="0"><hide mode="Combat"/></view><view kind="control" device="11111111-1111-4111-8111-111111111111" control="button 1" zoom="150" x="-40" y="12"><select id="b1"/></view></views>"#;

fn with_views() -> String {
    PROFILE.replace("</modes>", &format!("</modes>{VIEWS}"))
}

fn load(text: &str) -> ProfileModel {
    ProfileModel::load(text, None, &LoadContext::default()).unwrap()
}

fn save(model: &mut ProfileModel) -> String {
    let mut written = Vec::new();
    model
        .save(
            Path::new("p.xml"),
            |_| None,
            |_, bytes| {
                written = bytes.to_vec();
                Ok(())
            },
        )
        .unwrap();
    String::from_utf8(written)
        .unwrap()
        .trim_start_matches('\u{feff}')
        .to_owned()
}

/// 16 S55: the views a file holds are written again by a Save.
#[test]
fn a_save_keeps_the_files_views() {
    let mut model = load(&with_views());
    let written = save(&mut model);
    assert!(written.contains(r#"<views current="1">"#), "{written}");
    assert!(
        written.contains(r#"control="button 1" zoom="150" x="-40" y="12""#),
        "{written}"
    );
    assert!(written.contains(r#"<hide mode="Combat"/>"#), "{written}");
}

/// D-16-VIEWS (94 a): the views leave the document as it is read: the compared text (History,
/// recovery copies, the Run's copy, a Device Pack) has none, the profile opens clean, and the
/// file the next Save writes has them back; read again, they are the same.
#[test]
fn the_views_are_kept_outside_the_compared_text() {
    let mut model = load(&with_views());
    assert_eq!(model.views().list.len(), 2);
    assert_eq!(model.views().current, 1);
    assert!(model.document().views.is_default());
    assert!(!model.xml_text().contains("<views"));
    assert!(!model.has_unsaved_changes());
    let written = save(&mut model);
    assert_eq!(written, model.file_text());
    assert!(!model.saved_snapshot().unwrap().contains("<views"));
    assert!(!model.has_unsaved_changes());
    let back = load(&written);
    assert_eq!(back.views(), model.views());
    assert_eq!(back.xml_text(), model.xml_text());
}

/// 94 a: changing the views is not an edit: no edit counted, no "*", and the next Save writes
/// them; the profile stays clean after it.
#[test]
fn setting_the_views_never_marks_the_profile_changed() {
    let mut model = load(PROFILE);
    assert!(!model.looks_unsaved());
    let edits = model.edit_count();
    let mut views = Views::default();
    views.list.push(ViewRecord::new(ViewKind::Device {
        device: DEVICE.to_owned(),
    }));
    views.list[0].kind = ViewKind::Overview(Hidden {
        unbound: true,
        ..Hidden::default()
    });
    views.current = 1;
    model.set_views(views.clone());
    assert_eq!(model.views(), &views);
    assert_eq!(model.edit_count(), edits);
    assert!(!model.looks_unsaved());
    assert!(!model.has_unsaved_changes());
    let written = save(&mut model);
    assert!(written.contains(r#"<hide unbound="all"/>"#), "{written}");
    assert!(!model.looks_unsaved());
    assert_eq!(load(&written).views(), &views);
}

/// 16 S55: a profile whose views are the default is written as it was (no section), and
/// `set_views` makes the list whole (the Overview first).
#[test]
fn default_views_write_no_section_and_set_views_tidies() {
    let mut model = load(PROFILE);
    assert_eq!(model.file_text(), model.xml_text());
    assert!(!save(&mut model).contains("<views"));
    let device = ViewRecord::new(ViewKind::Device {
        device: DEVICE.to_owned(),
    });
    model.set_views(Views {
        list: vec![device.clone()],
        current: 0,
    });
    assert!(matches!(model.views().list[0].kind, ViewKind::Overview(_)));
    assert_eq!(model.views().list[1], device);
    assert_eq!(model.views().current, 1, "the device view is still shown");
}
