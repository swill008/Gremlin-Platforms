// SPDX-License-Identifier: GPL-3.0-only

//! The reads the rules ask the owners for.

use serde_json::Value;

/// What the model reads from the Library's owner (`api.library`). Each returns `None` where
/// the owner has no such function, gave nothing or raised (Python logs and goes on with "").
pub trait Reads {
    /// `library.search(text)`: the keys of the matching devices and saved setups. `None`: it
    /// failed (the matches are then empty).
    fn search(&mut self, text: &str) -> Option<Vec<String>>;
    /// `library.inputs(key)`: the counts of buttons, axes and hats.
    fn inputs(&mut self, key: &str) -> Option<Value>;
    /// `library.photo(key)`: a saved setup's photo path.
    fn photo(&mut self, key: &str) -> Option<String>;
    /// `library.device_photo(folder)`: a module's shown picture, a path or a URL.
    fn device_photo(&mut self, folder: &str) -> Option<String>;
    /// `library.note_seen(changed)` (`_note_seen`): told in `refresh` before the rows are
    /// rebuilt, as Python tells it. The default tells nothing.
    fn note_seen(&mut self, _changed: &[String]) {}
    /// `library.edited(device_key)` (10 S82): `{setup, module, bindings}` of the device's
    /// active configuration when the stick was edited since, `{}` when not. The default
    /// knows of no edits.
    fn edited(&mut self, _device_key: &str) -> Option<Value> {
        None
    }
}
