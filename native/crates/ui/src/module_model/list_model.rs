// SPDX-License-Identifier: GPL-3.0-only

// Included into `module_model.rs` (`include!`), so the cxx-qt bridge sees its private names.
// Owns `ModuleListModel` (Main.qml): Home's status cards, with their reload and refresh timers.

/// Rust state behind `ModuleListModel`.
pub struct ModuleListModelRust {
    id: u64,
    home: Home,
    last_saved_path: String,
    reload_timer: Restart,
    refresh_timer: Restart,
    joy: Pending<(String, String, Option<i64>)>,
    gate: Gate<(usize, Notice)>,
    sizes_snap: Option<mw::Sizes>,
    view_snap: Option<mw::ViewSnap>,
    dest_timer: Option<TimerHandle>,
}

impl Default for ModuleListModelRust {
    fn default() -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
            home: Home::new(),
            last_saved_path: String::new(),
            reload_timer: Restart::default(),
            refresh_timer: Restart::default(),
            joy: Pending::default(),
            gate: Gate::default(),
            sizes_snap: None,
            view_snap: None,
            dest_timer: None,
        }
    }
}

impl Drop for ModuleListModelRust {
    fn drop(&mut self) {
        if let Some(timer) = self.dest_timer.take() {
            timer.cancel();
        }
        let id = self.id;
        qobject::modules_home_gone(id);
        HOME_HELD
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(of, _), _| *of != id);
    }
}

impl cxx_qt::Initialize for qobject::ModuleListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = self.id;
        qobject::register_home(&self, id);
        LIVE_HOME
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
        if let Some(be) = backend() {
            let profile = be.profile_id();
            self.as_mut()
                .rust_mut()
                .home
                .forget_steps_on_switch(profile);
            let _ = self.as_mut().rust_mut().home.take_effects();
        }
        self.as_mut().reload_now();
        if let Some(be) = backend() {
            let snap = mw::sizes(be.status());
            self.as_mut().rust_mut().sizes_snap = Some(snap);
        }
        // Every 50 ms while the model lives.
        let handle = self.qt_thread();
        let own: Arc<OnceLock<TimerHandle>> = Arc::new(OnceLock::new());
        let own2 = Arc::clone(&own);
        let life = epoch();
        let timer = clock::program().call_every(
            "Home output poll",
            DEST_POLL,
            Arc::new(move || {
                // The model is gone (its window closed), or quieted: the timer stops.
                if life != epoch() || handle.queue(|m| m.poll_dest_last()).is_err() {
                    if let Some(t) = own2.get() {
                        t.cancel();
                    }
                }
            }),
        );
        let _ = own.set(timer.clone());
        self.as_mut().rust_mut().dest_timer = Some(timer);
    }
}

impl qobject::ModuleListModel {
    // -- running rules and effects --

    /// Runs `f` (the rules) with the notice gate held; then the notices that waited, then the
    /// effects the rules recorded, in order.
    fn rules<R>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut Home, &dyn ModulesBackend) -> R,
    ) -> Option<R> {
        let be = backend()?;
        self.as_mut().rust_mut().gate.hold();
        let out = {
            let mut st = self.as_mut().rust_mut();
            f(&mut st.home, be.as_ref())
        };
        let waiting = self.as_mut().rust_mut().gate.release();
        let effects = self.as_mut().rust_mut().home.take_effects();
        // Record and replay: each notice at the point among the effects where it came,
        // where a nested handler ran.
        for step in interleave(effects, waiting) {
            match step {
                Step::Effect(effect) => self.as_mut().run(vec![effect]),
                Step::Notice(note) => self.as_mut().handle_notice(note),
            }
        }
        Some(out)
    }

    fn run(mut self: Pin<&mut Self>, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Reload => self.as_mut().reload_now(),
                Effect::PanesChanged => self.as_mut().panes_changed(),
                Effect::ConfigChanged => {
                    if let Some(be) = backend() {
                        be.config_changed();
                    }
                }
                Effect::StepsChanged => self.as_mut().steps_changed(),
                Effect::SetCardPhoto(slug) => self.as_mut().set_card_photo(&slug),
                Effect::PersistLog(line) => {
                    if let Some(be) = backend() {
                        be.plog(&line);
                    }
                }
                Effect::DataChanged { first, last, roles } => {
                    let a = self.index(first as i32, 0, &QModelIndex::default());
                    let b = self.index(last as i32, 0, &QModelIndex::default());
                    self.as_mut().data_changed(&a, &b, &roles_list(&roles));
                }
                Effect::BeginReset => self.as_mut().begin_reset_model(),
                Effect::EndReset => self.as_mut().end_reset_model(),
                Effect::FocusChanged => self.as_mut().focus_changed(),
                Effect::TargetsChanged => self.as_mut().targets_changed(),
                Effect::NamesChanged => self.as_mut().names_changed(),
                Effect::CantSendChanged => self.as_mut().cant_send_changed(),
                Effect::ClaimsChanged => self.as_mut().claims_changed(),
                Effect::LastChanged => self.as_mut().last_changed(),
                Effect::ClearClaimCaches => {
                    if let Some(be) = backend() {
                        be.clear_claims(self.id);
                    }
                }
            }
        }
    }

    /// Reads the view settings and rebuilds the card list from scratch.
    fn reload_now(mut self: Pin<&mut Self>) {
        // A reload reads the view settings, so it is the point later changes are measured from.
        if let Some(be) = backend() {
            self.as_mut().rust_mut().view_snap = Some(mw::ViewSnap::read(be.status()));
        }
        self.rules(|h, be| h.reload(be.status(), be.cards()));
    }

    /// Refreshes the existing cards in place, without resetting the list.
    fn refresh_inplace(self: Pin<&mut Self>) {
        self.rules(|h, be| h.refresh_inplace(be.status(), be.cards()));
    }

    /// Sets the photo shown on the card with this slug.
    fn set_card_photo(mut self: Pin<&mut Self>, slug: &str) {
        let Some(be) = backend() else { return };
        let count = self.home.rows.len();
        for idx in 0..count {
            if self.home.rows[idx].slug != slug {
                continue;
            }
            let (name, guid) = {
                let row = &self.home.rows[idx];
                (row.raw().to_string(), row.guid.clone())
            };
            // The photo and the image flag from one read of the module file.
            let file = be.module_reads(&mw::BuildReads::default(), &name, &guid);
            self.as_mut().rust_mut().home.rows[idx].photo = file.photo.clone();
            let row = self.home.rows[idx].clone();
            let image = match file.image {
                Some(image) => mw::takes_image(&row) && image,
                None => be.has_image(&row),
            };
            self.as_mut().rust_mut().home.rows[idx].has_image = image;
            let ix = self.index(idx as i32, 0, &QModelIndex::default());
            self.as_mut()
                .data_changed(&ix, &ix, &roles_list(&[USER_ROLE + 11, USER_ROLE + 24]));
        }
    }

    // -- notices and timers --

    fn take_notice(mut self: Pin<&mut Self>, note: Notice) {
        let at = self.home.effect_count();
        if let Some((_, note)) = self.as_mut().rust_mut().gate.arrive((at, note)) {
            self.handle_notice(note);
        }
    }

    /// The window can be seen again (01 S207): the newest input of each device goes to its card.
    fn seen_again(mut self: Pin<&mut Self>) {
        let id = self.id;
        let held: Vec<Notice> = {
            let mut all = HOME_HELD.lock().unwrap_or_else(|e| e.into_inner());
            let keys: Vec<(u64, String)> =
                all.keys().filter(|(of, _)| *of == id).cloned().collect();
            keys.iter().filter_map(|key| all.remove(key)).collect()
        };
        for note in held {
            self.as_mut().take_notice(note);
        }
    }

    fn gremlin_notice(self: Pin<&mut Self>, kind: &QString, a: &QString, b: &QString, n: f64) {
        self.take_notice(Notice {
            kind: kind.to_string(),
            a: a.to_string(),
            b: b.to_string(),
            n,
        });
    }

    fn handle_notice(mut self: Pin<&mut Self>, note: Notice) {
        match note.kind.as_str() {
            // device_change_event
            "devices" => self.schedule_reload(),
            // profileChanged: _schedule_reload, then _forget_steps_on_switch
            "profile" => {
                self.as_mut().schedule_reload();
                let Some(be) = backend() else { return };
                let profile = be.profile_id();
                self.rules(|h, _| h.forget_steps_on_switch(profile));
            }
            // configChanged: _schedule_refresh, then _follow_card_sizes
            "config" => {
                self.as_mut().schedule_refresh();
                self.as_mut().follow_view_options();
                self.follow_card_sizes();
            }
            "bindings" => {
                self.rules(|h, be| {
                    h.refresh_targets(&be.wires(), &be.cant_send_bindings());
                    h.refresh_vjoy_states(be.cards());
                });
            }
            "names" => {
                self.rules(|h, be| h.follow_names(be.cards()));
            }
            "files" => self.refresh_inplace(),
            "logical" => self.set_card_photo("logical"),
            "cantsend" => {
                self.rules(|h, be| {
                    h.refresh_cant_send(&be.cant_send_bindings());
                    h.refresh_vjoy_states(be.cards());
                });
            }
            // InputModuleRuntime().event: the newest per device, once per loop turn.
            "joy" => {
                let hid = (!note.n.is_nan()).then_some(note.n as i64);
                let key = core_modules::guid_key(&note.a);
                let first = self
                    .as_mut()
                    .rust_mut()
                    .joy
                    .push(&key, (note.a.clone(), note.b.clone(), hid));
                if first {
                    let handle = self.qt_thread();
                    let _ = handle.queue(|m| m.drain_joy());
                }
            }
            "joy-inline" => {
                let hid = (!note.n.is_nan()).then_some(note.n as i64);
                self.apply_joy(&note.a, &note.b, hid);
            }
            _ => {}
        }
    }

    /// Compact view, Show disconnected and Show devices without a module follow a change made
    /// in Options at once (gripe 18, 01 S44).
    fn follow_view_options(mut self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let now = mw::ViewSnap::read(be.status());
        let step = mw::ViewSnap::follow(self.view_snap, now);
        if self.view_snap.is_none() {
            self.as_mut().rust_mut().view_snap = Some(now);
            return;
        }
        self.as_mut().rust_mut().view_snap = Some(now);
        if step.panes {
            self.as_mut().panes_changed();
        }
        if step.reload {
            self.as_mut().reload_now();
        }
    }

    fn follow_card_sizes(mut self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let sizes = mw::sizes(be.status());
        if self.sizes_snap.as_ref() == Some(&sizes) {
            return;
        }
        self.as_mut().rust_mut().sizes_snap = Some(sizes);
        self.panes_changed();
    }

    fn drain_joy(mut self: Pin<&mut Self>) {
        let items = self.as_mut().rust_mut().joy.drain();
        for (guid, kind, hid) in items {
            self.as_mut().apply_joy(&guid, &kind, hid);
        }
    }

    fn apply_joy(self: Pin<&mut Self>, guid: &str, kind: &str, hid: Option<i64>) {
        let id = self.id;
        self.rules(|h, be| {
            h.apply_joy(
                guid,
                kind,
                hid,
                &|direction| be.last_from_hid(direction),
                &|row: &Card, kind, hid| {
                    be.source_friendly(id, &row.slug, row.raw(), &row.guid, kind, hid)
                },
                &|g, k, i| be.osc_address(g, k, i),
            );
        });
    }

    fn schedule_reload(mut self: Pin<&mut Self>) {
        let n = self.as_mut().rust_mut().reload_timer.start();
        let handle = self.qt_thread();
        let life = epoch();
        clock::program().call_after(
            "Home reload",
            RELOAD_DELAY,
            Box::new(move || {
                if life != epoch() {
                    return;
                }
                let _ = handle.queue(move |mut m| {
                    if m.as_mut().rust_mut().reload_timer.fire(n) {
                        m.reload_now();
                    }
                });
            }),
        );
    }

    fn schedule_refresh(mut self: Pin<&mut Self>) {
        let n = self.as_mut().rust_mut().refresh_timer.start();
        let handle = self.qt_thread();
        let life = epoch();
        clock::program().call_after(
            "Home refresh",
            REFRESH_DELAY,
            Box::new(move || {
                if life != epoch() {
                    return;
                }
                let _ = handle.queue(move |mut m| {
                    if m.as_mut().rust_mut().refresh_timer.fire(n) {
                        m.refresh_inplace();
                    }
                });
            }),
        );
    }

    /// Polls the last input of every destination card and updates the rows that changed.
    fn poll_dest_last(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let rows: Vec<(String, String, String)> = self
            .home
            .rows
            .iter()
            .filter(|r| r.direction == "dest")
            .map(|r| (r.slug.clone(), r.raw().to_string(), r.guid.clone()))
            .collect();
        let changed = be.dest_poll(self.id, &rows);
        if changed.is_empty() {
            return;
        }
        self.rules(|h, be| {
            for (slug, kind, hid, friendly) in &changed {
                let Some(idx) = h.rows.iter().position(|r| &r.slug == slug) else {
                    continue;
                };
                let guid = h.rows[idx].guid.clone();
                h.set_last(idx, kind, *hid, friendly, &|| {
                    be.osc_address(&guid, kind, *hid)
                });
            }
        });
    }

    // -- the list --

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.home.rows.len() as i32
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Ok(row) = usize::try_from(index.row()) else {
            return QVariant::default();
        };
        // The roles: UserRole + 1 .. + 25 (hasPhoto is in the card maps only).
        if !(USER_ROLE + 1..=USER_ROLE + 25).contains(&role) {
            return QVariant::default();
        }
        let Some(card) = self.home.rows.get(row) else {
            return QVariant::default();
        };
        let name = CARD_ROLES[(role - USER_ROLE - 1) as usize];
        let map = self.home.row_map(card);
        map.get(name).map_or_else(QVariant::default, variant_of)
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        role_hash(&CARD_ROLES[..25])
    }

    // -- properties --

    fn get_focused_slug(&self) -> QString {
        qs(&self.home.focus)
    }

    fn get_can_undo(&self) -> bool {
        self.home.can_undo()
    }

    fn get_can_redo(&self) -> bool {
        self.home.can_redo()
    }

    fn get_compact_view(&self) -> bool {
        backend().is_some_and(|be| self.home.compact_view(be.status()))
    }

    fn get_show_disconnected(&self) -> bool {
        // On until the user turns it off, as the setting's default.
        backend().is_none_or(|be| self.home.show_disconnected(be.status()))
    }

    fn get_split_mode(&self) -> QString {
        backend().map_or_else(|| qs("none"), |be| qs(&self.home.split_mode(be.status())))
    }

    fn get_split_ratio(&self) -> f64 {
        backend().map_or(0.5, |be| self.home.split_ratio(be.status()))
    }

    // -- slots --

    fn reload(self: Pin<&mut Self>) {
        self.reload_now();
    }

    fn set_focus(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, _| h.set_focus(&slug));
    }

    fn axis_short(&self, number: i32) -> QString {
        backend().map_or_else(QString::default, |be| qs(&be.axis_short(i64::from(number))))
    }

    fn view_config_json(&self, device_name: &QString, guid: &QString) -> QString {
        let Some(be) = backend() else {
            return QString::default();
        };
        let name = device_name.to_string();
        let doc = if name.is_empty() {
            Map::new()
        } else {
            be.view_doc(&name, &guid.to_string())
        };
        qs(&mw::view_config_json(Some(&doc)))
    }

    fn save_view_config(
        mut self: Pin<&mut Self>,
        device_name: &QString,
        guid: &QString,
        json_text: &QString,
    ) -> bool {
        let Some(be) = backend() else { return false };
        let name = gremlin_core::pytext::strip(&device_name.to_string()).to_string();
        if name.is_empty() {
            return false;
        }
        let text = json_text.to_string();
        if mw::parse_view_incoming(&text).is_none() {
            return false;
        }
        let Some(path) = be.save_view(&name, &guid.to_string(), &text) else {
            return false;
        };
        self.as_mut().view_changed();
        plog(be.as_ref(), "save view ok", &[("path", str_repr(&path))]);
        self.as_mut().rust_mut().last_saved_path = path;
        true
    }

    fn last_saved_path(&self) -> QString {
        qs(&self.last_saved_path)
    }

    fn other_dest_views(&self, current_name: &QString) -> QString {
        qs(&self.home.other_dest_views(&current_name.to_string()))
    }

    fn ignore_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.ignore_slug(be.status(), &slug));
    }

    fn hide_selected(self: Pin<&mut Self>, slugs_csv: &QString) {
        let csv = slugs_csv.to_string();
        self.rules(|h, be| h.hide_selected(be.status(), &csv));
    }

    fn unignore_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.unignore_slug(be.status(), &slug));
    }

    fn unignore_all(self: Pin<&mut Self>) {
        self.rules(|h, be| h.unignore_all(be.status()));
    }

    fn hidden_list(&self) -> QList<QVariant> {
        backend().map_or_else(QList::default, |be| {
            strings_list(&self.home.hidden_list(be.status()))
        })
    }

    fn hidden_cards(&self) -> QList<QVariant> {
        let Some(be) = backend() else {
            return QList::default();
        };
        let items: Vec<Value> = self
            .home
            .hidden_cards(be.status())
            .into_iter()
            .map(|(slug, name)| json!({"slug": slug, "name": name}))
            .collect();
        list_of(&items)
    }

    /// `dropSlugBefore`: the unstack's reload runs before the move reads the cards.
    fn drop_slug_before(mut self: Pin<&mut Self>, slug: &QString, before_slug: &QString) {
        let (slug, before) = (slug.to_string(), before_slug.to_string());
        let Some(open) = self
            .as_mut()
            .rules(|h, be| h.open_step(be.status(), "Move Card", false, None))
        else {
            return;
        };
        self.as_mut()
            .rules(|h, be| h.unstack_slug(be.status(), &slug));
        self.as_mut()
            .rules(|h, be| h.move_slug_before(be.status(), &slug, &before));
        self.rules(|h, be| h.close_step(be.status(), open));
    }

    fn model_id(&self) -> f64 {
        self.id as f64
    }

    fn step_labels(&self) -> QVariant {
        let labels = json!({
            "undo": self.home.undo_labels(),
            "redo": self.home.redo_labels(),
        });
        variant_of(&labels)
    }

    fn visible_count(&self) -> i32 {
        self.home.visible_count() as i32
    }

    fn undo(self: Pin<&mut Self>) {
        self.rules(|h, be| h.undo(be.status()));
    }

    fn redo(self: Pin<&mut Self>) {
        self.rules(|h, be| h.redo(be.status()));
    }

    fn forget_steps(self: Pin<&mut Self>) {
        self.rules(|h, _| h.forget_steps());
    }

    fn begin_divider(self: Pin<&mut Self>) {
        self.rules(|h, be| h.begin_divider(be.status()));
    }

    fn end_divider(self: Pin<&mut Self>, ratio: f64) {
        self.rules(|h, be| h.end_divider(be.status(), ratio));
    }

    fn set_compact_view(self: Pin<&mut Self>, compact: bool) {
        self.rules(|h, be| h.set_compact_view(be.status(), compact));
    }

    fn set_show_disconnected(self: Pin<&mut Self>, on: bool) {
        self.rules(|h, be| h.set_show_disconnected(be.status(), on));
    }

    fn set_split_mode(self: Pin<&mut Self>, mode: &QString) {
        let mode = mode.to_string();
        self.rules(|h, be| h.set_split_mode(be.status(), &mode));
    }

    fn set_split_ratio(self: Pin<&mut Self>, ratio: f64) {
        self.rules(|h, be| h.set_split_ratio(be.status(), ratio));
    }

    fn pile_leaders(&self, direction: &QString) -> QList<QVariant> {
        backend().map_or_else(QList::default, |be| {
            strings_list(&self.home.pile_leaders(be.status(), &direction.to_string()))
        })
    }

    fn pile_members(&self, leader: &QString) -> QList<QVariant> {
        backend().map_or_else(QList::default, |be| {
            strings_list(&self.home.pile_members(be.status(), &leader.to_string()))
        })
    }

    fn card_width(&self, slug: &QString) -> i32 {
        self.card_side(&slug.to_string(), true)
    }

    fn card_height(&self, slug: &QString) -> i32 {
        self.card_side(&slug.to_string(), false)
    }

    /// `cardWidth` / `cardHeight`: `int(_sizes().get(slug, (0, 0))[i])` through a Qt `int`
    /// result. A saved size past 32 bits can't be a Qt `int`: it is logged and the QML call
    /// fails.
    fn card_side(&self, slug: &str, width: bool) -> i32 {
        let Some(be) = backend() else { return 0 };
        let Some((w, h)) = mw::sizes(be.status()).get(slug) else {
            return 0;
        };
        let side = if width { w } else { h };
        if let Some(n) = side.as_i64().and_then(|n| i32::try_from(n).ok()) {
            return n;
        }
        be.slot_overflow(&side.text(), side.as_i64().is_none());
        qobject::modules_throw(self);
        0
    }

    fn set_pile_size(self: Pin<&mut Self>, slug: &QString, width: i32, height: i32) {
        let slug = slug.to_string();
        self.rules(|h, be| {
            h.set_pile_size(be.status(), &slug, i64::from(width), i64::from(height))
        });
    }

    fn reset_card_size(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.reset_card_size(be.status(), &slug));
    }

    fn reset_selected_sizes(self: Pin<&mut Self>, slugs_csv: &QString) {
        let csv = slugs_csv.to_string();
        self.rules(|h, be| h.reset_selected_sizes(be.status(), &csv));
    }

    fn clear_card_settings(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.clear_card_settings(be.status(), &slug));
    }

    fn reset_all_card_sizes(self: Pin<&mut Self>) {
        self.rules(|h, be| h.reset_all_card_sizes(be.status()));
    }

    fn stack_selected(self: Pin<&mut Self>, leader: &QString, slugs_csv: &QString) {
        let (leader, csv) = (leader.to_string(), slugs_csv.to_string());
        self.rules(|h, be| h.stack_selected(be.status(), &leader, &csv));
    }

    fn unstack_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.unstack_slug(be.status(), &slug));
    }

    fn unstack_all(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.unstack_all(be.status(), &slug));
    }

    fn raise_slug(self: Pin<&mut Self>, slug: &QString) {
        let slug = slug.to_string();
        self.rules(|h, be| h.raise_slug(be.status(), &slug));
    }

    fn card_map(&self, slug: &QString) -> QVariant {
        QVariant::from(&map_of(&self.home.card_map(&slug.to_string())))
    }

    /// The device's card, also while its card isn't on Home (03 S150); {} when it has none.
    fn card_for_guid(&self, guid: &QString) -> QVariant {
        let map = backend()
            .map(|be| self.home.card_for_guid(be.cards(), &guid.to_string()))
            .unwrap_or_default();
        QVariant::from(&map_of(&map))
    }

    /// `setCardImage`.
    fn set_card_image(mut self: Pin<&mut Self>, slug: &QString, file_url: &QString) -> bool {
        let Some(be) = backend() else { return false };
        let (slug, url) = (slug.to_string(), file_url.to_string());
        if slug != "logical" {
            let Some(row) = self.image_row(&slug) else {
                return false;
            };
            if !be.local_file(&url) {
                return false;
            }
            let name = row.raw().to_string();
            let label = if be.has_image(&row) {
                "Change Device Image"
            } else {
                "Add Device Image"
            };
            let done = self
                .as_mut()
                .rules(|h, be| {
                    h.step(
                        be.status(),
                        label,
                        false,
                        Some((&slug, &name, &row.guid)),
                        |_| be.set_device_image(&name, &row.guid, &url),
                    )
                })
                .unwrap_or(false);
            self.set_card_photo(&slug);
            return done;
        }
        if be.logical_damaged() {
            return false;
        }
        let label = if be.logical_has_photo() {
            "Change Device Image"
        } else {
            "Add Device Image"
        };
        let done = self
            .as_mut()
            .rules(|h, be| {
                h.step(be.status(), label, true, None, |_| {
                    be.set_logical_image(&url)
                })
            })
            .unwrap_or(false);
        if !done {
            return false;
        }
        self.set_card_photo(&slug);
        true
    }

    /// `removeCardImage`.
    fn remove_card_image(mut self: Pin<&mut Self>, slug: &QString) -> bool {
        let Some(be) = backend() else { return false };
        let slug = slug.to_string();
        if slug != "logical" {
            let Some(row) = self.image_row(&slug) else {
                return false;
            };
            let name = row.raw().to_string();
            let done = self
                .as_mut()
                .rules(|h, be| {
                    h.step(
                        be.status(),
                        "Remove Device Image",
                        false,
                        Some((&slug, &name, &row.guid)),
                        |_| be.remove_device_image(&name, &row.guid),
                    )
                })
                .unwrap_or(false);
            self.set_card_photo(&slug);
            return done;
        }
        if be.logical_damaged() {
            return false;
        }
        let done = self
            .as_mut()
            .rules(|h, be| {
                h.step(be.status(), "Remove Device Image", true, None, |_| {
                    be.remove_logical_image()
                })
            })
            .unwrap_or(false);
        if !done {
            return false;
        }
        self.set_card_photo(&slug);
        true
    }

    /// The card with this slug when it takes an image, else none.
    fn image_row(&self, slug: &str) -> Option<Card> {
        self.home
            .rows
            .iter()
            .find(|r| r.slug == slug)
            .filter(|r| mw::takes_image(r))
            .cloned()
    }

    fn shown_name(&self, guid: &QString, raw_name: &QString) -> QString {
        qs(&self
            .home
            .shown_name(&guid.to_string(), &raw_name.to_string()))
    }

    fn bound_line(self: Pin<&mut Self>, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self
            .rules(|h, be| h.bound_line(be.cards(), &name))
            .unwrap_or_else(|| "Driven by: [nothing]".to_string()))
    }

    fn first_card_map(&self, direction: &QString) -> QVariant {
        QVariant::from(&map_of(&self.home.first_card_map(&direction.to_string())))
    }

    fn focused_card_map(&self) -> QVariant {
        QVariant::from(&map_of(&self.home.focused_card_map()))
    }

    fn notify_claims(self: Pin<&mut Self>) {
        self.refresh_inplace();
    }

    fn store(&self, name: &str, args: &[&str]) -> Value {
        backend().map_or(Value::Null, |be| be.store_call(name, args))
    }

    fn store_text(&self, name: &str, args: &[&str]) -> String {
        match self.store(name, args) {
            Value::String(s) => s,
            _ => String::new(),
        }
    }

    fn module_file_names(&self, guid: &QString, device_name: &QString) -> QList<QVariant> {
        let name = device_name.to_string();
        if name.is_empty() {
            return QList::default();
        }
        match self.store("module_file_names", &[&name, &guid.to_string()]) {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        }
    }

    fn module_file_for(&self, guid: &QString, device_name: &QString) -> QString {
        let name = device_name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        qs(&self.store_text("module_file_for", &[&name, &guid.to_string()]))
    }

    fn device_id_for(&self, guid: &QString, device_name: &QString) -> QString {
        let name = device_name.to_string();
        if name.is_empty() {
            return QString::default();
        }
        qs(&self.store_text("id_key", &[&name, &guid.to_string()]))
    }

    fn maps_folder_url(&self) -> QString {
        qs(&self.store_text("maps_folder_url", &[]))
    }

    fn imported_folder_url(&self, guid: &QString, device_name: &QString) -> QString {
        qs(&self.store_text(
            "imported_folder_url",
            &[&device_name.to_string(), &guid.to_string()],
        ))
    }

    fn module_file_exists(&self, guid: &QString, device_name: &QString) -> bool {
        let name = device_name.to_string();
        if name.is_empty() {
            return false;
        }
        self.store("module_file_exists", &[&name, &guid.to_string()]) == Value::Bool(true)
    }

    /// After an import or its Undo: `signal.configChanged`, then the cards read again.
    fn after_store_change(mut self: Pin<&mut Self>) {
        self.as_mut().run(vec![Effect::ConfigChanged]);
        self.refresh_inplace();
    }

    fn import_module_file(
        self: Pin<&mut Self>,
        guid: &QString,
        device_name: &QString,
        file_name: &QString,
        direction: &QString,
    ) -> QString {
        let message = self.store_text(
            "import_module_file",
            &[
                &device_name.to_string(),
                &guid.to_string(),
                &file_name.to_string(),
                &direction.to_string(),
            ],
        );
        if message.starts_with("Imported ") {
            self.after_store_change();
        }
        qs(&message)
    }

    fn import_can_undo(&self, guid: &QString, device_name: &QString) -> bool {
        self.store(
            "import_can_undo",
            &[&device_name.to_string(), &guid.to_string()],
        ) == Value::Bool(true)
    }

    fn drop_import_undo(&self, guid: &QString, device_name: &QString) {
        self.store(
            "drop_import_undo",
            &[&device_name.to_string(), &guid.to_string()],
        );
    }

    fn undo_last_import(self: Pin<&mut Self>, guid: &QString, device_name: &QString) -> QString {
        self.undo_import_by("undo_last_import", guid, device_name)
    }

    fn undo_last_import_anyway(
        self: Pin<&mut Self>,
        guid: &QString,
        device_name: &QString,
    ) -> QString {
        self.undo_import_by("undo_last_import_anyway", guid, device_name)
    }

    /// The Undo of "Import from" through the store slot `slot`; a done one reads the list again.
    fn undo_import_by(
        self: Pin<&mut Self>,
        slot: &str,
        guid: &QString,
        device_name: &QString,
    ) -> QString {
        let message = self.store_text(slot, &[&device_name.to_string(), &guid.to_string()]);
        if message.starts_with("Undone") {
            self.after_store_change();
        }
        qs(&message)
    }

    fn import_undo_question(&self, guid: &QString, device_name: &QString) -> QString {
        qs(&self.store_text(
            "import_undo_question",
            &[&device_name.to_string(), &guid.to_string()],
        ))
    }

    fn delete_preview(&self, device_name: &QString, guid: &QString) -> QString {
        qs(&self.store_text(
            "delete_preview",
            &[&device_name.to_string(), &guid.to_string()],
        ))
    }

    /// `deleteDevice`: the card's layout goes (not a Home step), the list is read again, and a
    /// card that is gone leaves the card order.
    fn delete_device(mut self: Pin<&mut Self>, device_name: &QString, guid: &QString) -> QString {
        let name = device_name.to_string();
        let raw = self.store_text("delete_device", &[&name, &guid.to_string()]);
        let Ok(data) = gremlin_core::pyjson::parse(&raw) else {
            return qs(&raw);
        };
        if !data.get("ok").is_some_and(mw::truthy) {
            return qs(&raw);
        }
        let Some(be) = backend() else {
            return qs(&raw);
        };
        let slug = be.card_key(&name);
        if data.get("stub").is_some_and(mw::truthy) {
            mw::remember_stub(be.status(), &slug);
        }
        self.as_mut()
            .rules(|h, be| h.clear_card_settings_inner(be.status(), &slug));
        if self.home.focus == slug {
            self.as_mut().rust_mut().home.focus.clear();
        }
        self.as_mut().reload_now();
        if !self.home.rows.iter().any(|r| r.slug == slug) {
            let order = mw::order_slugs(be.status());
            if order.contains(&slug) {
                let left: Vec<String> = order.into_iter().filter(|s| *s != slug).collect();
                mw::set_order(be.status(), &left);
            }
        }
        qs(&raw)
    }

    fn start_fresh(mut self: Pin<&mut Self>, device_name: &QString, guid: &QString) -> QString {
        let copy = self.store_text(
            "start_fresh",
            &[&device_name.to_string(), &guid.to_string()],
        );
        if copy.is_empty() {
            return QString::default();
        }
        self.as_mut().run(vec![Effect::ConfigChanged]);
        self.reload_now();
        qs(&copy)
    }

    fn delete_module_file(self: Pin<&mut Self>, guid: &QString, device_name: &QString) -> QString {
        let message = self.store_text(
            "delete_module_file",
            &[&device_name.to_string(), &guid.to_string()],
        );
        if message.is_empty() {
            self.after_store_change();
        }
        qs(&message)
    }
}
