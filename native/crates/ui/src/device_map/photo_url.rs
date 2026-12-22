// SPDX-License-Identifier: GPL-3.0-only

//! The device's photo as every screen shows it (`profilePhotoUrl`,
//! `generatedPhotoUrl`, `_photo_url`, `_want_device_photo`) and the look cache of
//! `adjustedPhotoUrl`, with the module store's background-plane rules they stand on
//! (`is_background`, `visible_background`, `device_photo_ref`,
//! `shown_photo_ref`, `device_image_ref`). The three plane questions that need the store's
//! device lookup (`makes_device_photo`, `device_photo_current`) and the request to make the
//! picture ([`PlaneStore::want_device_photo`]) are reached through [`PlaneStore`]; they move
//! into `core::module_store` with the rest of the store (merge note).

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gremlin_core::py_repr::value_str;
use serde_json::{Map, Value};

use super::edit::{as_uri, device_image_ref};
use super::hardware::HardwareRules;
use super::pictures::{find_picture, normal_ref, picture_ref, PICTURES};
use super::pynum::truthy;

/// `store.DEVICE_PHOTO`: the device's background picture file.
pub const DEVICE_PHOTO: &str = "device-photo.png";
/// `_LOOK_CACHE`: how many adjusted photos the cache keeps.
pub const LOOK_CACHE: usize = 12;

/// What the store decides for a device.
pub trait PlaneStore {
    /// `store.makes_device_photo(doc, folder)`.
    fn makes_device_photo(&self, doc: &Value, folder: Option<&Path>) -> bool;
    /// `store.device_photo_current(folder, doc)`.
    fn device_photo_current(&self, folder: &Path, doc: &Value) -> bool;
    /// `device_photo.want(device_name, guid)`: asks for the picture to be made again.
    fn want_device_photo(&self, device_name: &str, guid: &str);
}

/// `is_background`: a map layer on the background plane.
fn is_background(node: &Value) -> bool {
    node.get("plane").and_then(Value::as_str) == Some("background")
}

/// `visible_background`: the background nodes a composite draws, not hidden, in order.
pub fn visible_background(doc: &Value) -> Vec<&Value> {
    let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
        return Vec::new();
    };
    nodes
        .iter()
        .filter(|n| n.is_object() && is_background(n) && !truthy(n.get("hidden")))
        .collect()
}

/// `device_photo_ref`: "pictures/<name>" of the bottom background picture, "" when none.
pub fn device_photo_ref(doc: &Value) -> String {
    let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
        return String::new();
    };
    let found = nodes.iter().find(|n| {
        n.is_object() && is_background(n) && n.get("shape").and_then(Value::as_str) == Some("image")
    });
    match found {
        Some(node) => {
            let src = match node.get("src") {
                Some(s) if truthy(Some(s)) => value_str(s),
                _ => String::new(),
            };
            normal_ref(&src)
        }
        None => String::new(),
    }
}

/// `shown_photo_ref`: what every place that shows "the device's photo" uses.
pub fn shown_photo_ref(
    plane: &dyn PlaneStore,
    doc: &Value,
    exists: &dyn Fn(&str) -> bool,
) -> String {
    if plane.makes_device_photo(doc, None) {
        let map = doc.as_object().cloned().unwrap_or_default();
        let image = device_image_ref(&map);
        if !image.is_empty() && exists(&image) {
            return image;
        }
        let reference = picture_ref(DEVICE_PHOTO);
        if !visible_background(doc).is_empty() && exists(&reference) {
            return reference;
        }
    }
    device_photo_ref(doc)
}

impl HardwareRules<'_> {
    /// `profilePhotoUrl(name)` (`with_image`) and `generatedPhotoUrl(name)` (without the device
    /// image): the photo's file URL with its modification time, "" when none is the device's
    /// own. Asking never changes the object's document.
    pub fn photo_url(
        &mut self,
        plane: &dyn PlaneStore,
        device_name: &str,
        with_image: bool,
    ) -> String {
        let base = self.dir(device_name);
        let read = self.store.read_path(&self.store.module_file_in(&base));
        self.photo_url_from(plane, device_name, with_image, read)
    }

    /// [`Self::photo_url`] over a module document the caller has already read (a build's own
    /// read), so the file is not read again.
    pub fn photo_url_from(
        &mut self,
        plane: &dyn PlaneStore,
        device_name: &str,
        with_image: bool,
        read: Map<String, Value>,
    ) -> String {
        let base = self.dir(device_name);
        let own = base.join(PICTURES);
        let doc = Value::Object(read);
        let exists = |reference: &str| find_picture(&base, reference, None).is_some();
        // The background part is asked for even when the image wins: the background picture is
        // still made.
        let mut background: Map<String, Value> = doc.as_object().cloned().unwrap_or_default();
        background.shift_remove("deviceImage");
        let generated = shown_photo_ref(plane, &Value::Object(background), &exists);
        self.want_device_photo(plane, device_name, &base, &doc, &generated);
        let reference = if with_image {
            shown_photo_ref(plane, &doc, &exists)
        } else {
            generated
        };
        let found = if reference.is_empty() {
            None
        } else {
            find_picture(&base, &reference, None)
        };
        if let Some(found) = found {
            let same = match (
                found.parent().map(std::fs::canonicalize),
                std::fs::canonicalize(&own).ok(),
            ) {
                (Some(Ok(a)), Some(b)) => a == b,
                // `Path.resolve()` of a missing folder is lexical; both exist for a found file.
                _ => false,
            };
            if same {
                if let Ok(stamp) = std::fs::metadata(&found).and_then(|m| m.modified()) {
                    if let Ok(d) = stamp.duration_since(UNIX_EPOCH) {
                        return format!("{}?t={}", as_uri(&found), d.as_nanos());
                    }
                }
            }
        }
        // No photo: none, never another device's.
        String::new()
    }

    /// `_want_device_photo`: asks for the device's background picture to be made again when it is
    /// missing or no longer matches the background.
    fn want_device_photo(
        &mut self,
        plane: &dyn PlaneStore,
        device_name: &str,
        base: &Path,
        doc: &Value,
        shown: &str,
    ) {
        let made = shown == picture_ref(DEVICE_PHOTO);
        let stale = if made {
            !plane.device_photo_current(base, doc)
        } else {
            // Outputs and the Logical Device get none (`makes_device_photo`); a file left in
            // their folder is removed by the maker.
            (!visible_background(doc).is_empty() && plane.makes_device_photo(doc, Some(base)))
                || base.join(PICTURES).join(DEVICE_PHOTO).is_file()
        };
        if stale {
            plane.want_device_photo(device_name, &self.device_guid());
        }
    }
}

// --- adjustedPhotoUrl's cache ------------------------------------------------------------

/// `adjustedPhotoUrl`'s file name for a look: `photo-<key>.png`, the key the first 16 hex
/// digits of the SHA-1 of "source|stamp|bright|contrast|grey" (three decimals each). `stamp`
/// is the picture's `st_mtime_ns`, "" when it can't be read.
pub fn look_file_name(source: &str, stamp: &str, bright: f64, contrast: f64, grey: f64) -> String {
    let text = format!("{source}|{stamp}|{bright:.3}|{contrast:.3}|{grey:.3}");
    let key = gremlin_core::fingerprint::sha1_hex(text.as_bytes(), 16);
    format!("photo-{key}.png")
}

/// The look cache's files to delete after a new one is written: all but the latest
/// [`LOOK_CACHE`] by modification time (`sorted(..., key=mtime)`, stable). `files` in the
/// order the folder lists them.
pub fn stale_look_files(files: &[(PathBuf, i128)]) -> Vec<PathBuf> {
    let mut sorted: Vec<&(PathBuf, i128)> = files.iter().collect();
    sorted.sort_by_key(|(_, mtime)| *mtime);
    let keep_from = sorted.len().saturating_sub(LOOK_CACHE);
    sorted[..keep_from].iter().map(|(p, _)| p.clone()).collect()
}

/// `adjustedPhotoUrl`'s first step: the look, None when it changes nothing.
pub fn look_of(look: &Value) -> Option<(f64, f64, f64)> {
    let (b, c, g) = super::hardware::look_values(look);
    (b != 0.0 || c != 0.0 || g != 0.0).then_some((b, c, g))
}

/// `adjustedPhotoUrl`'s source: a `qrc:` address loses "qrc", anything else is a local path.
pub fn look_source(url: &str, to_local: &dyn Fn(&str) -> PathBuf) -> String {
    let text = url;
    match text.strip_prefix("qrc:") {
        Some(rest) => format!(":{rest}"),
        None => to_local(text).display().to_string(),
    }
}

#[cfg(test)]
mod tests;
