// SPDX-License-Identifier: GPL-3.0-only

//! Making a model and loading one: construction, `load`, the hooks and rules a caller sets,
//! the OSC inputs, and the plain accessors.

use super::*;

impl ProfileModel {
    /// A new, empty profile: unsaved until [`mark_clean`](Self::mark_clean).
    pub fn new() -> Self {
        let doc = Profile::default();
        Self {
            groups: Vec::new(),
            settings: Settings::default(),
            options_macro_delay: settings::FALLBACK_MACRO_DELAY,
            fpath: None,
            id: NEXT_PROFILE_ID.fetch_add(1, Ordering::Relaxed),
            edits: 0,
            outside: OutsideEdits::program(),
            saved_snapshot: None,
            unsaved_seen: None,
            load_warnings: LoadWarnings::default(),
            characters_replaced: false,
            unknown_types: Vec::new(),
            bound_types: HashMap::new(),
            made_types: HashMap::new(),
            new_id: Box::new(random_uuid),
            other_unsaved: None,
            edit_lock: None,
            rules: None,
            osc: None,
            osc_missing: Vec::new(),
            scripts_dir: None,
            box_drafts: Default::default(),
            change_guards: Vec::new(),
            obj_gen: HashMap::new(),
            next_gen: 1,
            renamed: Vec::new(),
            mode_steps: modes::ModeSteps::default(),
            api_changed: Vec::new(),
            first_places: HashMap::new(),
            views: crate::flow::Views::default(),
            new_item_grid: None,
            drawn_heights: HashMap::new(),
            binding_undo: undo_list::BindingUndo::default(),
            insert_made_modes: Vec::new(),
            insert_outside: None,
            settings_open: false,
            doc,
        }
    }

    /// An empty profile that knows what a load needs from the program (File > New takes the
    /// same [`LoadContext`] a load does).
    pub fn new_in(ctx: &LoadContext) -> Self {
        let mut model = Self::new();
        model.options_macro_delay = ctx.options_macro_delay;
        model.rules.clone_from(&ctx.rules);
        model.osc.clone_from(&ctx.osc);
        model.scripts_dir.clone_from(&ctx.scripts_dir);
        model
    }

    /// Reads a profile file's text; counts as saved. Version 17 only: a file in the old layout
    /// (16 S279, by number or by shape) is refused with [`GremlinError::old_layout`] and nothing
    /// is made of it (the open profile stays as it was, 16 S303).
    pub fn load(text: &str, fpath: Option<PathBuf>, ctx: &LoadContext) -> Result<Self> {
        // Parsed, the version checked, then the root reader reads the
        // settings first (the elements it requires), then the library, then the inputs.
        let root = profile_xml::parse_element(text)?;
        // ONE-TIME (OT-8): an old-layout file is named before anything else is checked in it.
        let readable = !profile_xml::is_old_layout(&root)
            && root
                .attribute("version")
                .and_then(|v| v.trim().parse::<u32>().ok())
                .is_some_and(|v| profile_xml::READABLE_VERSIONS.contains(&v));
        if readable {
            let settings = root
                .elements()
                .find(|e| e.tag == "settings")
                .ok_or_else(|| profile_error("Missing settings node in profile."))?;
            Settings::check_element(settings)?;
        }
        // F1, F2, F3 (post-C batch 1): the reader gives an id that two starts, a start and a
        // box, or two connections of one box or start have anew to the later one (the one
        // owner, flow::fresh_duplicate_ids; the same file gives the same ids), so nothing is
        // lost and the leave-out below takes only the dangling connection; it is said in one
        // line.
        let (mut doc, mode_warnings, fresh) = profile_xml::read_with_fresh_ids(text)?;
        let mut model = Self::new_in(ctx);
        model.fpath = fpath;
        model.settings = Settings::from_element(&doc.settings);
        let entries: Vec<&Element> = doc.library.iter().collect();
        library_check(&entries).map_err(profile_error)?;
        if let Some(known) = &ctx.known_action_types {
            for kind in doc.library.iter().filter_map(|a| a.attribute("type")) {
                if !known.iter().any(|k| k == kind)
                    && !model.unknown_types.iter().any(|k| k == kind)
                {
                    model.unknown_types.push(kind.to_owned());
                }
            }
        }
        if !model.unknown_types.is_empty() {
            log::warn!(
                target: "system",
                "The profile has actions of a type this program doesn't have ({}); they are \
                 kept as they are.",
                model.unknown_types.join(", ")
            );
            model.load_warnings.push(LoadWarning::new(
                WarningKind::Note,
                format!(
                    "This profile has actions of a type this program doesn't have: {}. They are \
                     kept as they are and saved with the profile, but do nothing.",
                    model.unknown_types.join(", ")
                ),
            ));
        }
        model.load_warnings.extend(mode_warnings);
        if let Some(warning) = load_repair::fresh_ids_report(&doc, &fresh) {
            model.load_warnings.push(warning);
        }
        // 05 S67, 04 S26: a connection to a box the file doesn't have is left out and told once;
        // the file itself changes only at Save. A loop with no Wait box is no load error: the
        // graph lists it, Health names it and a Run leaves its boxes out (04 S105).
        let left_out = leave_out_missing_connections(&mut doc);
        // F4 (post-C batch 1; 04 S14 "written too", 16 S316): a box nothing reaches and no lane
        // holds is kept, in the first mode's lane, and named: on the missing-connection line
        // when the load left one out, else in a line of its own.
        let kept = load_repair::keep_unreached_boxes(&mut doc);
        if let Some(warning) = load_repair::kept_boxes_report(left_out, &kept) {
            model.load_warnings.push(warning);
        }
        let inputs = doc.inputs.clone();
        model.doc = doc;
        // D-16-VIEWS: the views leave the document before its text is taken as saved.
        model.views = std::mem::take(&mut model.doc.views);
        model.doc.version = profile_xml::CURRENT_VERSION;
        model.check_startup_mode();
        for mut input in inputs {
            normalize_input(&mut input);
            if let Some(missing) = model.read_osc_input(&mut input) {
                model.osc_missing.push(missing);
            }
            model.group_mut(&input.device_id).push(input);
        }
        model.warn_unlisted_modes();
        model.warn_missing_osc();
        model.sync();
        model.bind_types(ctx.known_action_types.as_deref());
        // Opening changes nothing the file doesn't hold: the profile counts as saved (04 S25).
        let text = model.xml_text();
        model.set_saved(text);
        Ok(model)
    }

    /// Ids for new actions come from `source` (tests: fixed ids).
    pub fn set_id_source(&mut self, source: impl FnMut() -> String + Send + 'static) {
        self.new_id = Box::new(source);
    }

    /// Files the profile's Save also writes (Logical Device, OSC, Device Bindings layouts)
    /// have unsaved changes.
    pub fn set_other_unsaved(&mut self, check: Option<Box<dyn Fn() -> bool + Send>>) {
        self.other_unsaved = check;
    }

    /// The profile's end of THE one edit lock (04 S49, D-04-NO-PROFILE-EDITS-RUNNING): the
    /// program's own `editing_locked` (owned by
    /// `ProfileHost`), handed over by `ProfileHost::bind`; this is the same lock, not a second
    /// one. The edit surfaces read it through [`refuse_edit`](Self::refuse_edit): a binding's
    /// edits, an action's edits and the action tree, the modes, the scripts; the one Undo list
    /// through [`lock_refusal`](Self::lock_refusal).
    pub fn set_edit_lock(&mut self, locked: Option<Box<dyn Fn() -> bool + Send>>) {
        self.edit_lock = locked;
    }

    /// A Run is going, so profile edits are refused (see [`set_edit_lock`](Self::set_edit_lock)).
    pub fn edits_locked(&self) -> bool {
        self.edit_lock.as_ref().is_some_and(|locked| locked())
    }

    /// The guard every edit surface passes (04 S49): true while a Run is going, with the
    /// program's existing log line and nothing else (no new message text anywhere); the
    /// edit then does nothing. A box's place is the one exception: `move_boxes` doesn't ask.
    pub fn refuse_edit(&self) -> bool {
        if !self.edits_locked() {
            return false;
        }
        log::info!(target: "system", "{EDIT_REFUSED_TEXT}");
        true
    }

    /// The lock as the one Undo list asks it (04 S49): while a Run is going a step is refused
    /// with "The profile is running." (and [`refuse_edit`](Self::refuse_edit)'s log line) unless
    /// it `passes`: a move of boxes (`StepKind::Move`) and the OSC page's feedback steps.
    pub(super) fn lock_refusal(&self, passes: bool) -> Option<Refusal> {
        (!passes && self.refuse_edit()).then(Refusal::running)
    }

    /// The refusal as an error, for the edits that answer a `Result` (shown nowhere; the
    /// callers log it).
    pub(crate) fn refused_error() -> GremlinError {
        // UNLOGGED: a refused edit is silent apart from the INFO "Edit refused" line
        // `refuse_edit` writes (04 S49).
        GremlinError::Profile(crate::error::ErrorText::unlogged(EDIT_REFUSED_TEXT))
    }

    /// Options > Action > Macro > Default delay, written while the profile follows it.
    pub fn set_options_macro_delay(&mut self, delay: f64) {
        self.options_macro_delay = delay;
        self.sync();
    }

    /// What makes an action unfinished (see [`ActionRules`]); None: every action is
    /// finished.
    pub fn set_rules(&mut self, rules: Option<Arc<ActionRules>>) {
        self.rules = rules;
    }

    pub fn rules(&self) -> Option<&ActionRules> {
        self.rules.as_deref()
    }

    /// OSC's rows for OSC inputs; set before [`refresh_osc_items`](Self::refresh_osc_items).
    pub fn set_osc_lookup(&mut self, osc: Option<OscLookup>) {
        self.osc = osc;
    }

    // ---- OSC inputs ----------------------------------------------------------------

    /// Reads one input from a file and refreshes it from OSC: an OSC
    /// input takes the current type and number of its uid (or of its type and number when
    /// it has none); a uid OSC doesn't have leaves it as it was and returns its key (it is
    /// missing). `None`: not an OSC input, or found.
    pub(super) fn read_osc_input(&self, input: &mut Input) -> Option<InputKey> {
        if !is_osc_device(&input.device_id) {
            return None;
        }
        let osc = self.osc.as_ref()?;
        let key = InputKey::of(input);
        let number = Some(key.input_id);
        let (ident, uid) = osc.resolve(input.osc_uid.as_deref(), Some(key.input_type), number);
        input.osc_uid = uid;
        match ident {
            Some((kind, id)) => {
                input.input_type = kind.name().to_owned();
                input.input_id = id.to_string();
                None
            }
            None => Some(key),
        }
    }

    /// Every OSC input takes its uid's current number
    /// (or is flagged missing); after OSC's rows change, and before a Run.
    pub fn refresh_osc_items(&mut self) {
        if self.osc.is_none() {
            return;
        }
        let mut groups = std::mem::take(&mut self.groups);
        let mut missing = Vec::new();
        let mut changed = false;
        for input in groups.iter_mut().flat_map(|(_, items)| items.iter_mut()) {
            let before = input.clone();
            if let Some(key) = self.read_osc_input(input) {
                missing.push(key);
            }
            changed |= *input != before;
        }
        self.groups = groups;
        self.osc_missing = missing;
        if changed {
            self.note_edit();
        }
        self.sync();
    }

    /// OSC's file has no input with this OSC input's uid.
    pub fn is_osc_missing(&self, key: &InputKey) -> bool {
        self.osc_missing.contains(key)
    }

    /// Bindings on OSC inputs OSC's file doesn't have
    /// are kept (they point at their uid, never re-targeted) and named in a load warning
    /// (D-09-OSC-FILE decision 2).
    pub(super) fn warn_missing_osc(&mut self) {
        let count = self
            .osc_missing
            .iter()
            .filter(|key| self.input(key).is_some_and(|i| !i.bindings.is_empty()))
            .count();
        if count > 0 {
            let plural = count != 1;
            self.load_warnings.push(LoadWarning::new(
                WarningKind::Note,
                format!(
                    "{count} binding{} in this profile {} on OSC inputs that no longer exist; they are kept but do nothing.",
                    if plural { "s" } else { "" },
                    if plural { "are" } else { "is" },
                ),
            ));
        }
    }

    /// The document the wiring builds from.
    pub fn document(&self) -> &Profile {
        &self.doc
    }

    /// Unique per model (with [`edit_count`](Self::edit_count), says whether anything
    /// changed since a recovery tick).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// This model's edits and the outside ones ([`note_outside_edit`]): one
    /// count.
    pub fn edit_count(&self) -> u64 {
        self.edits + self.outside.count()
    }

    /// The outside edits this model counts (the program's unless set).
    pub fn set_outside_edits(&mut self, outside: Arc<OutsideEdits>) {
        self.outside = outside;
        self.unsaved_seen = None;
    }

    /// This model's own edits, without the program-wide outside ones (a test that
    /// counts one call's edits while other tests run).
    pub fn own_edit_count(&self) -> u64 {
        self.edits
    }

    /// Something this profile saves changed where no edit operation sees it.
    pub fn note_edit(&mut self) {
        self.edits += 1;
    }

    pub fn fpath(&self) -> Option<&Path> {
        self.fpath.as_deref()
    }

    pub fn set_fpath(&mut self, fpath: Option<PathBuf>) {
        self.fpath = fpath;
    }

    /// The file's read replaced characters it couldn't read (04, new encoding statement): said
    /// with the other load warnings ([`crate::error::CHARACTERS_REPLACED_SENTENCE`]), and a closed
    /// profile read that way is never written back ([`crate::file_text::kept_as_it_was`]).
    pub fn note_characters_replaced(&mut self) {
        self.characters_replaced = true;
        self.load_warnings.push(LoadWarning::new(
            WarningKind::Repaired,
            crate::error::CHARACTERS_REPLACED_SENTENCE.to_owned(),
        ));
    }

    /// True when the file's read replaced characters ([`Self::note_characters_replaced`]).
    pub fn characters_replaced(&self) -> bool {
        self.characters_replaced
    }

    /// What to tell the user after the load.
    pub fn load_warnings(&self) -> &[String] {
        self.load_warnings.texts()
    }

    /// The load warnings with what each says the reader did (H9): the converter's read-back
    /// fails on a repair or a drop and lists a note.
    pub fn load_warnings_with_kinds(&self) -> Vec<LoadWarning> {
        self.load_warnings.all()
    }

    /// Action types in the file this program doesn't have.
    #[cfg(test)]
    pub fn unknown_types(&self) -> &[String] {
        &self.unknown_types
    }
}
