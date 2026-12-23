// SPDX-License-Identifier: GPL-3.0-only

//! The rows of a pack document: `clip`, `item`, the picture rows and the "Device image" row.

use super::super::*;

/// At most 40 lines, then "And N more.".
pub(super) fn clip(lines: &[String]) -> String {
    const LIMIT: usize = 40;
    if lines.len() <= LIMIT {
        return lines.join("\n");
    }
    let hidden = lines.len() - LIMIT;
    let mut shown: Vec<String> = lines[..LIMIT].to_vec();
    shown.push(format!("And {hidden} more."));
    shown.join("\n")
}

/// One row of the import window: id, title, body, selected state and kind.
pub(super) fn item(id: &str, title: &str, body: &str, checked: bool, kind: &str) -> Doc {
    let mut row = Doc::new();
    row.insert("id".into(), id.into());
    row.insert("title".into(), title.into());
    row.insert("body".into(), body.into());
    row.insert("checked".into(), checked.into());
    row.insert("kind".into(), kind.into());
    row.insert("needs".into(), Value::Array(Vec::new()));
    row
}

/// A picture row of a pack document (the pack's picture dicts).
#[derive(Debug, Clone)]
pub(super) struct PictureRow {
    arc: String,
    pub(super) on_map: bool,
    pub(super) item: Doc,
}

/// The row of one picture: selected, with its address and whether the map uses it.
fn picture_item(arc: &str, title: &str, url: &str, on_map: bool) -> Doc {
    let mut row = item(&format!("pic:{arc}"), title, title, true, "image");
    row.insert("url".into(), url.into());
    row.insert("onMap".into(), on_map.into());
    row
}

/// Map pictures the Map row needs (08 S113), the bottom background
/// picture too (it goes with the background, 08 S75).
pub(super) fn zip_pictures(doc: &Doc, urls: &HashMap<String, String>) -> Vec<PictureRow> {
    let mut pictures: Vec<PictureRow> = Vec::new();
    let mut map_count = 0;
    for node in doc
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !is_picture(node) {
            continue;
        }
        let arc = path_name(&node.get("src").map(py_str).unwrap_or_default());
        // The device's background picture is made, never a map picture (07 S157).
        if arc.is_empty() || !urls.contains_key(&arc) || arc == DEVICE_PHOTO {
            continue;
        }
        if let Some(row) = pictures.iter_mut().find(|r| r.arc == arc) {
            row.on_map = true;
            row.item.insert("onMap".into(), true.into());
            continue;
        }
        map_count += 1;
        pictures.push(PictureRow {
            item: picture_item(
                &arc,
                &format!("Map image {map_count}"),
                urls.get(&arc).map_or("", String::as_str),
                true,
            ),
            arc,
            on_map: true,
        });
    }
    pictures
}

/// The "Device image" row (08 S75, 03 S52).
pub(super) fn image_item(
    prefix: &str,
    doc: &Doc,
    urls: Option<&HashMap<String, String>>,
) -> Option<Doc> {
    let reference = device_image_ref(doc);
    let arc = if reference.is_empty() {
        String::new()
    } else {
        path_name(&reference)
    };
    if arc.is_empty() || urls.is_some_and(|u| !u.contains_key(&arc)) {
        return None;
    }
    let mut row = item(
        &format!("{prefix}image"),
        "Device Image",
        "Device Image",
        true,
        "image",
    );
    row.insert(
        "url".into(),
        urls.and_then(|u| u.get(&arc))
            .cloned()
            .unwrap_or_default()
            .into(),
    );
    Some(row)
}
