// SPDX-License-Identifier: GPL-3.0-only

//! Screen 23, part 1: the Device Mapping Editor's rules (Qt-free). Moved from
//! `gremlin/ui/hardware_profile.py`, `device_map_options.py`, `device_map_labels.py` and
//! `input_pairing.py`. The cxx-qt models (part b) call these; what needs Qt (`QJSValue`,
//! `grabWindow`, `QPrinter`, `QClipboard`, `QImage`, shiboken, event filters) stays in the
//! model layer, which hands the plain values in and takes the decisions out.

pub mod chips;
pub mod delete;
pub mod edit;
pub mod hardware;
pub mod labels;
pub mod options;
pub mod photo;
pub mod photo_url;
pub mod pictures;
pub mod pynum;
pub mod space_key;
