// SPDX-License-Identifier: GPL-3.0-only

//! MOD-PICS-LEFT (J2-W9A): the module store's device photo and Device Image writers
//! (`gremlin/modules/store.py`: `set_device_photo`, `set_device_image`, `remove_device_image`,
//! `shown_photo_ref`, `photo_files` and what they stand on: `fit_in_box`,
//! `background_picture_node`, `device_image_name`). A separate block of `core::module_pictures`
//! so the Modules page and the Device Map's photo maker use one copy.
//!
//! Same rules as [`PictureWorld`]'s other writers: every file goes through the store's atomic
//! write, a module file through [`ModuleStore::update_path`], and `StoreHost` runs the writers
//! one at a time under its one edit lock.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use serde_json::{json, Map, Value};

use super::*;
use crate::py_repr::value_str;

/// `store.DEVICE_IMAGE_KEY`.
pub const DEVICE_IMAGE_KEY: &str = "deviceImage";
/// `store.DEVICE_IMAGE_STEM`.
pub const DEVICE_IMAGE_STEM: &str = "device-image";
/// `store.IMAGE_EXT`.
pub const IMAGE_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".bmp"];
/// `store.PAGE_W` and `PAGE_H`: the Device Mapping Editor's page.
pub const PAGE_W: f64 = 32000.0;
pub const PAGE_H: f64 = 18000.0;
/// `store.PHOTO_FRAME`: where the device's photo is fitted, as page fractions.
pub const PHOTO_FRAME: (f64, f64, f64, f64) = (0.125, 0.125, 0.75, 0.75);

/// `store.device_image_name(src)`: `device-image` and the picked file's extension
/// (`IMAGE_EXT`, else `.jpg`).
pub fn device_image_name(src: &str) -> String {
    let (_, ext) = stem_suffix(&path_name(src));
    let ext = ext.to_lowercase();
    let ext = if IMAGE_EXT.contains(&ext.as_str()) {
        ext
    } else {
        ".jpg".to_owned()
    };
    format!("{DEVICE_IMAGE_STEM}{ext}")
}

/// `store.fit_in_box`: a picture of `width` x `height` pixels fitted inside `box_` (page
/// fractions), keeping its shape, centred. Unknown size: the box itself.
pub fn fit_in_box(box_: (f64, f64, f64, f64), width: f64, height: f64) -> (f64, f64, f64, f64) {
    let (fx, fy, fw, fh) = box_;
    if width <= 0.0 || height <= 0.0 {
        return (fx, fy, fw, fh);
    }
    let (box_w, box_h) = (fw * PAGE_W, fh * PAGE_H);
    let scale = (box_w / width).min(box_h / height);
    let out_w = width * scale / PAGE_W;
    let out_h = height * scale / PAGE_H;
    (
        fx + (fw - out_w) / 2.0,
        fy + (fh - out_h) / 2.0,
        out_w,
        out_h,
    )
}

/// `uuid.uuid4().hex[:12]`: 12 random hex digits (std's per-process random keys; no new
/// dependency).
fn random_hex12() -> String {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u8(0);
    format!("{:016x}", hasher.finish())[..12].to_owned()
}

/// `store.background_picture_node(ref, box)` with the layer's id given.
pub fn background_picture_node_with_id(
    reference: &str,
    box_: (f64, f64, f64, f64),
    id: &str,
) -> Value {
    let (fx, fy, fw, fh) = box_;
    json!({
        "kind": "draw",
        "rot": 0,
        "fill": "filled",
        "color": "#14532D",
        "border": "#22C55E",
        "stroke": 2,
        "opacity": 1,
        "pad": 8,
        "around": [],
        "id": id,
        "shape": "image",
        "src": reference,
        "locked": false,
        "pinned": false,
        "sockets": [],
        "fx": fx,
        "fy": fy,
        "fw": fw,
        "fh": fh,
        "plane": "background",
    })
}

/// `store.background_picture_node(ref, box)`: a new background picture layer.
pub fn background_picture_node(reference: &str, box_: (f64, f64, f64, f64)) -> Value {
    background_picture_node_with_id(reference, box_, &format!("d_bg{}", random_hex12()))
}

/// `store._bottom_picture_index(nodes)`: where the bottom background picture is.
fn bottom_picture_index(nodes: &[Value]) -> Option<usize> {
    nodes.iter().position(|n| {
        n.get("plane").and_then(Value::as_str) == Some("background")
            && n.get("shape").and_then(Value::as_str) == Some("image")
    })
}

/// `float(value)` for the values a layer's box could hold; `None` where Python raised
/// `TypeError` or `ValueError`.
fn py_float(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::String(s) => {
            let t = s.trim();
            match t.to_lowercase().as_str() {
                "inf" | "+inf" | "infinity" | "+infinity" => Some(f64::INFINITY),
                "-inf" | "-infinity" => Some(f64::NEG_INFINITY),
                "nan" | "+nan" | "-nan" => Some(f64::NAN),
                _ => t
                    .replace('_', "")
                    .parse::<f64>()
                    .ok()
                    .filter(|_| !t.starts_with('_') && !t.ends_with('_') && !t.contains("__")),
            }
        }
        _ => None,
    }
}

fn key_text(node: &Map<String, Value>, key: &str) -> String {
    match node.get(key) {
        Some(v) if truthy(Some(v)) => value_str(v),
        _ => String::new(),
    }
}

/// `store.shown_photo_ref(doc, exists)` for a world that tells which documents get the
/// background picture.
impl PictureWorld<'_> {
    /// `store.photo_files(name, guid)`: the device photo's files: `pictures/photo.<ext>` and
    /// `photo_<name>.<ext>`, each pattern sorted by name (Windows: case ignored).
    pub fn photo_files(&self, name: &str, guid: &str) -> Vec<PathBuf> {
        let pictures = self.pictures_dir(name, guid);
        if !pictures.is_dir() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for prefix in ["photo.", "photo_"] {
            let mut found: Vec<PathBuf> = fs::read_dir(&pictures)
                .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.path())).collect())
                .unwrap_or_default();
            found.retain(|p| {
                p.is_file()
                    && p.file_name()
                        .is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(prefix))
            });
            found.sort_by_key(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
            });
            out.extend(found);
        }
        out
    }

    /// `store.module_file(name, guid)`: `<device folder>/module.json`.
    pub fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        module_file_in(&self.device_dir(name, guid))
    }

    /// `store.set_device_photo(doc, ref, folder)`: makes `reference` the device's photo, the
    /// bottom background picture (07 S127). An existing one shows the new picture in its
    /// place (fitted in its box); without one, a new bottom layer fitted to the photo frame.
    /// "" removes it.
    pub fn set_device_photo(&self, doc: &mut Doc, reference: &str, folder: Option<&Path>) {
        self.set_device_photo_with_id(doc, reference, folder, &|| {
            format!("d_bg{}", random_hex12())
        });
    }

    /// [`PictureWorld::set_device_photo`] with the new layer's id given (tests).
    pub fn set_device_photo_with_id(
        &self,
        doc: &mut Doc,
        reference: &str,
        folder: Option<&Path>,
        new_id: &dyn Fn() -> String,
    ) {
        if !matches!(doc.get("nodes"), Some(Value::Array(_))) {
            doc.insert("nodes".into(), Value::Array(Vec::new()));
        }
        let text = reference.trim();
        let Some(Value::Array(nodes)) = doc.get_mut("nodes") else {
            return;
        };
        let index = bottom_picture_index(nodes);
        if text.is_empty() {
            if let Some(i) = index {
                nodes.remove(i);
            }
            return;
        }
        let (width, height) = self.picture_size(folder, text);
        let Some(i) = index else {
            let box_ = fit_in_box(PHOTO_FRAME, width as f64, height as f64);
            nodes.insert(0, background_picture_node_with_id(text, box_, &new_id()));
            return;
        };
        let Some(node) = nodes[i].as_object_mut() else {
            return;
        };
        if key_text(node, "src").trim() == text {
            return;
        }
        node.insert("src".into(), Value::String(text.to_owned()));
        node.shift_remove("srcUrl");
        node.shift_remove("lookUrl");
        // The old picture's crop means nothing on another picture.
        node.shift_remove("crop");
        let defaults = [PHOTO_FRAME.0, PHOTO_FRAME.1, PHOTO_FRAME.2, PHOTO_FRAME.3];
        let read: Option<Vec<f64>> = ["fx", "fy", "fw", "fh"]
            .iter()
            .zip(defaults)
            .map(|(key, default)| match node.get(*key) {
                Some(v) => py_float(v),
                None => Some(default),
            })
            .collect();
        let box_ = match read.as_deref() {
            Some([fx, fy, fw, fh]) => (*fx, *fy, *fw, *fh),
            _ => PHOTO_FRAME,
        };
        let (fx, fy, fw, fh) = fit_in_box(box_, width as f64, height as f64);
        for (key, value) in [("fx", fx), ("fy", fy), ("fw", fw), ("fh", fh)] {
            node.insert(key.into(), json!(value));
        }
    }

    /// `store.shown_photo_ref(doc, exists)`: what every place that shows "the device's photo"
    /// uses (07 S127, S157, D-03-DEVICE-IMAGE): for an input module, its Device Image when
    /// set and `exists(it)`, else the device's background picture when the map has a visible
    /// background and `exists(its ref)`; else the bottom background picture. Outputs and the
    /// Logical Device always get the bottom background picture.
    pub fn shown_photo_ref(&self, doc: &Value, exists: &dyn Fn(&str) -> bool) -> String {
        if self.makes_device_photo(Some(doc), None) {
            let image = device_zip::device_image_ref(doc);
            if !image.is_empty() && exists(&image) {
                return image;
            }
            let reference = picture_ref(DEVICE_PHOTO);
            if !visible_background(doc).is_empty() && exists(&reference) {
                return reference;
            }
        }
        device_zip::device_photo_ref(doc)
    }

    /// `store.set_device_image(name, guid, src, who, as_name)`: outside any edit (the Home
    /// card menu): copies `src` into the device's `pictures/` under a free device-image name,
    /// names it in the module file (one write, one History entry) and then drops the
    /// previous image's file. "" (nothing written) for an output or the Logical Device, a
    /// damaged module file (reported, 03 S64) or a failed write (the new file is removed
    /// again). The new ref.
    pub fn set_device_image(
        &self,
        name: &str,
        guid: &str,
        src: &PictureSrc,
        who: &str,
        as_name: &str,
    ) -> String {
        if !self.is_input(name, guid) {
            return String::new();
        }
        let path = self.module_file(name, guid);
        if !module_file_io::damage_reason(&path).is_empty() {
            let _ = self.store.update_path(&path, |_| false, who, true);
            return String::new();
        }
        let written = (|| -> Result<(String, bool, PathBuf), WriteError> {
            let data = picture_bytes(src)?;
            let pictures = self.ensure_device_dir(name, guid)?.join(PICTURES);
            let named = match (as_name.is_empty(), src) {
                (false, _) => as_name.to_owned(),
                (true, PictureSrc::Path(p)) => p.to_string_lossy().into_owned(),
                (true, PictureSrc::Bytes(_)) => String::new(),
            };
            let (file, same) = free_picture_name(
                &device_image_name(&named),
                &data,
                std::slice::from_ref(&pictures),
                true,
            );
            let dest = pictures.join(&file);
            if !same {
                self.put_picture_at(&dest, &PictureSrc::Bytes(data))?;
            }
            Ok((file, same, dest))
        })();
        let (file, same, dest) = match written {
            Ok(done) => done,
            Err(error) => {
                self.store.hooks().warn(&format!(
                    "Device Image for {name} could not be written: {}",
                    error.text
                ));
                return String::new();
            }
        };
        let reference = picture_ref(&file);
        let wrote = self.update(name, guid, who, |doc| {
            doc.insert(DEVICE_IMAGE_KEY.into(), Value::String(reference.clone()));
            true
        });
        if !wrote.unwrap_or(false) {
            if !same && fs::remove_file(&dest).is_err() && dest.exists() {
                self.store.hooks().warn(&format!(
                    "Picture {} could not be removed",
                    py_path_text(&dest)
                ));
            }
            return String::new();
        }
        self.remove_unused_pictures(name, guid, None);
        reference
    }

    /// `store.update(name, guid, change, who)`: `update_path` on the device's module file (its
    /// folder is made on the first write).
    pub fn update(
        &self,
        name: &str,
        guid: &str,
        who: &str,
        change: impl FnOnce(&mut Doc) -> bool,
    ) -> Result<bool, WriteError> {
        let path = self.module_file(name, guid);
        let mut made_dir = Ok(());
        let done = self.store.update_path(
            &path,
            |doc| {
                let keep = change(doc);
                if keep {
                    made_dir = self.ensure_device_dir(name, guid).map(|_| ());
                }
                keep && made_dir.is_ok()
            },
            who,
            true,
        );
        // Python raised the OSError of `ensure_device_dir` out of the change function.
        made_dir?;
        done
    }

    /// `store.remove_device_image(name, guid, who)`: drops the module file's Device Image key
    /// and then its file (History keeps it with the entry). False when there was none, or the
    /// module file is damaged (reported).
    pub fn remove_device_image(
        &self,
        name: &str,
        guid: &str,
        who: &str,
    ) -> Result<bool, WriteError> {
        let path = self.module_file(name, guid);
        if !path.is_file() {
            return Ok(false);
        }
        let written = self.store.update_path(
            &path,
            |doc| doc.shift_remove(DEVICE_IMAGE_KEY).is_some(),
            who,
            true,
        )?;
        if written {
            self.remove_unused_pictures(name, guid, None);
        }
        Ok(written)
    }
}
