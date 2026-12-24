// SPDX-License-Identifier: GPL-3.0-only

//! The imported setups that wait for a stick (03 S153), over the program's owners: what
//! `DialogImportedSetup.qml` asks and what its two buttons do. The rules and the move are
//! `gremlin_core::imported_setup`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::config::Config;
use gremlin_core::history::History;
use gremlin_core::imported_setup::{leave, waiting, Adopter, Applied, Offer};
use gremlin_core::library_build::LibraryBuild;
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};
use gremlin_core::profile_model::refusal::PROFILE_RUNNING;
use gremlin_core::store_host::StoreHost;
use gremlin_core::sync::lock;
use gremlin_ui::imported_setup_model::{self, SetupQuestions};

use crate::layout_pages::HeldSlot;
use crate::library_wiring::ProgramLibrary;
use crate::runtime::Runtime;
use crate::test_mode::Engine;

pub(crate) struct ImportedSetups {
    engine: Weak<Engine>,
    library: Arc<crate::library_host::LibraryHost>,
    store: Arc<crate::library_store::LibraryStore>,
    files: Arc<StoreHost>,
    modules: PathBuf,
    config: Arc<Config>,
    history: Arc<History>,
    /// The Device Bindings page's unsaved layouts: the device's go with it.
    held: HeldSlot,
    notices: Arc<dyn NoticeHub>,
    /// The setup the open question is about.
    asked: Mutex<Option<Offer>>,
}

impl ImportedSetups {
    /// None when a part of the program is missing (the start has failed).
    pub(crate) fn new(
        runtime: &Runtime,
        library: &ProgramLibrary,
        config: &Arc<Config>,
        notices: &Arc<dyn NoticeHub>,
    ) -> Option<Arc<Self>> {
        let engine = runtime.engine()?;
        Some(Arc::new(Self {
            engine: Arc::downgrade(engine),
            library: Arc::clone(&library.host),
            store: Arc::clone(&library.store),
            files: Arc::clone(runtime.store_host()?),
            modules: engine.modules_dir(),
            config: Arc::clone(config),
            history: Arc::clone(&runtime.history()?.history),
            held: runtime.held().clone(),
            notices: Arc::clone(notices),
            asked: Mutex::default(),
        }))
    }

    /// The question's setup, unless a Run goes.
    fn offer(&self, engine: &Engine) -> Option<Offer> {
        if engine.run_active() {
            return None;
        }
        waiting(&self.modules, &engine.device_context())
    }

    fn apply(&self, engine: &Engine, offer: &Offer) -> Result<Applied, String> {
        if engine.run_active() {
            return Err(PROFILE_RUNNING.to_owned());
        }
        if self.offer(engine).as_ref() != Some(offer) {
            return Err(format!(
                "{} isn't connected, or the setup isn't there any more.",
                offer.stick.name
            ));
        }
        if self.files.store().map_edit_open(&offer.old_id) {
            return Err(
                "Its device map is open. Close the Device Mapping Editor first.".to_owned(),
            );
        }
        let build = LibraryBuild {
            lib: self.library.library(),
            env: &*self.store,
            profiles: self.library.profiles(),
        };
        let token = self
            .history
            .begin_group("Applied an imported setup", "modules", None);
        let applied = Adopter {
            store: &self.files,
            modules: &self.modules,
            profiles: self.library.profiles(),
            build: &build,
            config: &self.config,
        }
        .apply(offer);
        self.history.end_group(&token);
        let applied = applied?;
        self.follow(engine, offer);
        Ok(applied)
    }

    /// What the program holds in memory under the old id, and everyone who shows the device.
    fn follow(&self, engine: &Engine, offer: &Offer) {
        let (old, new) = (offer.old_id.as_str(), offer.stick.guid.as_str());
        engine.id_moved(old, new);
        if let Some(held) = self.held.get() {
            if let Some(unsaved) = held.pending_layout(old) {
                held.discard_pending(old);
                let layout = unsaved.layout.map(|layout| layout.to_value());
                held.set_pending_layout(new, layout.as_ref(), &unsaved.names, &offer.stick.name);
            }
        }
        // Restore Import would look for what it wrote under the old id.
        if let Some(pack) = gremlin_ui::device_pack_window::backend() {
            let _ = pack.drop_import_undo();
        }
        self.notices
            .send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
    }
}

/// What is said after Apply.
fn done_text(stick: &str, applied: &Applied) -> String {
    let mut text = format!("{stick} now has the imported setup.");
    if applied.open_changed {
        text.push_str(" Save the profile to keep its actions.");
    }
    if !applied.left.is_empty() {
        text.push_str(&format!(
            "\n\nThese profiles couldn't be read, so they weren't changed: {}.",
            applied.left.join(", ")
        ));
    }
    text
}

impl SetupQuestions for ImportedSetups {
    fn next(&self) -> Option<(String, String)> {
        let engine = self.engine.upgrade()?;
        let offer = self.offer(&engine)?;
        let said = (offer.question(), offer.file_line());
        *lock(&self.asked) = Some(offer);
        Some(said)
    }

    fn answer(&self, apply: bool) -> bool {
        let asked = lock(&self.asked).take();
        let (Some(offer), Some(engine)) = (asked, self.engine.upgrade()) else {
            return false;
        };
        if !apply {
            let left = leave(&self.files, &self.modules, &engine.device_context(), &offer);
            if let Err(error) = &left {
                log::error!(target: "system", "The imported setup's folder couldn't be written: {error}");
            }
            return left.is_ok();
        }
        match self.apply(&engine, &offer) {
            Ok(applied) => {
                self.notices.send(
                    Notice::ShowNotification {
                        title: "Imported Setup Applied".to_owned(),
                        text: done_text(&offer.stick.name, &applied),
                    },
                    Origin::Rust,
                );
                true
            }
            Err(why) => {
                self.notices.send(
                    Notice::ShowError {
                        message: "The imported setup wasn't applied.".to_owned(),
                        details: why,
                    },
                    Origin::Rust,
                );
                false
            }
        }
    }
}

/// The question's owner, asked again after every device change.
pub(crate) fn install(
    runtime: &Runtime,
    library: &ProgramLibrary,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
) {
    let (Some(setups), Some(engine)) = (
        ImportedSetups::new(runtime, library, config, notices),
        runtime.engine(),
    ) else {
        return;
    };
    imported_setup_model::install(setups);
    engine.follow_device_changes(Arc::new(imported_setup_model::changed));
}

#[cfg(test)]
mod tests;
