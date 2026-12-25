// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's views in the model (16 S55, D-16-VIEWS, 94 a): the one owner of the
//! views list. They are read from the file, written to it at the next Save, and kept outside the
//! document: a change to them makes no Undo step, no History entry and no notice, and never
//! marks the profile changed, so one made alone is lost if the profile is closed unsaved (as
//! approved).

use super::*;

impl ProfileModel {
    /// The views: the Overview first, then the views opened, and the one shown.
    pub fn views(&self) -> &crate::flow::Views {
        &self.views
    }

    /// Keeps `views`, made whole first ([`crate::flow::Views::tidy`]). Not an edit: no Undo
    /// step, no notice, and the profile's saved state stays as it was.
    pub fn set_views(&mut self, mut views: crate::flow::Views) {
        views.tidy();
        self.views = views;
    }

    /// The text a Save writes: [`ProfileModel::xml_text`] with the views' `<views>` section
    /// (none while they are the default, so the file is then the same text).
    pub fn file_text(&self) -> String {
        if self.views.is_default() {
            return self.xml_text();
        }
        let mut doc = self.writable().into_owned();
        doc.views = self.views.clone();
        profile_xml::write(&doc)
    }
}
