// SPDX-License-Identifier: GPL-3.0-only

//! The port calls of gripe list 2 items 2 and 14, kept apart from `mod.rs` (`PortImpl`'s
//! methods only delegate here): opening a folder for a plugin and the plugin notices.

use std::path::Path;

use gremlin_ui::plugins_port::{self, PluginNotice};

use super::{notices, PluginHost};

/// `plugin.openPath`: an existing folder opens in Explorer, anything else is refused.
pub(crate) fn open_path(host: &PluginHost, path: &str) -> String {
    plugins_port::open_existing(path, |folder: &Path| host.world().open_folder(folder))
}

/// The notices with each plugin's shown name.
pub(crate) fn notice_list(host: &PluginHost) -> Vec<PluginNotice> {
    notices::shown(|id| {
        host.found(id)
            .map_or_else(|| id.to_owned(), |f| f.manifest.name.clone())
    })
}
