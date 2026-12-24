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
            load_warnings: Vec::new(),
            unknown_types: Vec::new(),
            bound_types: HashMap::new(),
            made_types: HashMap::new(),
            clash_logged: HashSet::new(),
            new_id: Box::new(random_uuid),
            other_unsaved: None,
            edit_lock: None,
            rules: None,
            osc: None,
            osc_missing: Vec::new(),
            scripts_dir: None,
            drafts: Vec::new(),
            next_draft: 1,
            copied_from: HashMap::new(),
            change_guards: Vec::new(),
            obj_gen: HashMap::new(),
            next_gen: 1,
            renamed: Vec::new(),
            mode_steps: modes::ModeSteps::default(),
            api_changed: Vec::new(),
            binding_undo: undo_list::BindingUndo::default(),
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

    /// Reads a profile file's text; counts as saved.
    pub fn load(text: &str, fpath: Option<PathBuf>, ctx: &LoadContext) -> Result<Self> {
        // Parsed, the version checked, then the root reader reads the
        // settings first (the elements it requires), then the library, then the inputs.
        let root = profile_xml::parse_element(text)?;
        let readable = root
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
        let (mut doc, mode_warnings) = profile_xml::read_with_warnings(text)?;
        let mut model = Self::new_in(ctx);
        model.fpath = fpath;
        model.settings = Settings::from_element(&doc.settings);
        let mut ids: HashSet<&str> = HashSet::new();
        for action in &doc.library {
            let (Some(id), Some(kind)) = (action.attribute("id"), action.attribute("type")) else {
                return Err(profile_error("Incomplete library action specification"));
            };
            if !ids.insert(id) {
                return Err(profile_error(format!(
                    "Duplicate library action entry with id '{id}'"
                )));
            }
            if let Some(known) = &ctx.known_action_types {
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
            model.load_warnings.push(format!(
                "This profile has actions of a type this program doesn't have: {}. They are \
                 kept as they are and saved with the profile, but do nothing.",
                model.unknown_types.join(", ")
            ));
        }
        model.load_warnings.extend(mode_warnings);
        // 05 S67 (list 25): a link to an action the file doesn't have is left out and told
        // once; the file itself changes only at Save.
        if let Some(text) = leave_out_missing_children(&mut doc) {
            model.load_warnings.push(text);
        }
        // An action is read once every action it holds is;
        // one that holds an action the file doesn't have (or one of those) is left out
        // ("action resolution chain"), and a binding to it stops the load below.
        let library_ids = resolvable_actions(&doc.library);
        if library_ids.len() < doc.library.len() {
            log::error!(target: "system", "Loading profile failed due to action resolution chain");
            doc.library.retain(|a| {
                a.attribute("id")
                    .is_some_and(|id| library_ids.contains(&normalize_uuid(id)))
            });
        }
        let inputs = doc.inputs.clone();
        // A binding whose root action the library doesn't
        // have stops the load (a recovery copy or a Run copy of a profile with an unfinished
        // action inside another has one: the XML writer leaves the unfinished action out).
        for input in &inputs {
            let mut shown = input.clone();
            normalize_input(&mut shown);
            for binding in &shown.bindings {
                if !library_ids.contains(&normalize_uuid(&binding.root_action)) {
                    return Err(profile_error(format!(
                        "{} links to an invalid library item {}",
                        python_descriptor(&shown),
                        normalize_uuid(&binding.root_action)
                    )));
                }
            }
        }
        model.doc = doc;
        model.doc.version = profile_xml::CURRENT_VERSION;
        model.check_startup_mode();
        for mut input in inputs {
            normalize_input(&mut input);
            if let Some(missing) = model.read_osc_input(&mut input) {
                model.osc_missing.push(missing);
            }
            let key = InputKey::of(&input);
            for binding in &input.bindings {
                if let Ok(behavior) = InputType::from_name(&binding.behavior) {
                    let root = binding.root_action.clone();
                    model.bind_behavior(&root, behavior, &key.descriptor());
                }
            }
            model.group_mut(&input.device_id).push(input);
        }
        model.warn_unlisted_modes();
        model.warn_missing_osc();
        model.sync();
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
            self.load_warnings.push(format!(
                "{count} binding{} in this profile {} on OSC inputs that no longer exist; they are kept but do nothing.",
                if plural { "s" } else { "" },
                if plural { "are" } else { "is" },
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

    /// What to tell the user after the load.
    pub fn load_warnings(&self) -> &[String] {
        &self.load_warnings
    }

    /// Action types in the file this program doesn't have.
    #[cfg(test)]
    pub fn unknown_types(&self) -> &[String] {
        &self.unknown_types
    }
}
