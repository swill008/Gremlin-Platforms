// SPDX-License-Identifier: GPL-3.0-only

//! Screen 23, part 1: the Device Mapping Editor's rules (Qt-free). The cxx-qt models
//! (part b) call these; what needs Qt (`QJSValue`,
//! `grabWindow`, `QPrinter`, `QClipboard`, `QImage`, event filters) stays in the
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
