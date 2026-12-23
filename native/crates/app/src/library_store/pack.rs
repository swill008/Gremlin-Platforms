// SPDX-License-Identifier: GPL-3.0-only

//! `PackStore` and `PackWorld` for the Library store: the Device Pack import and the Logical
//! Device, OSC and the drivers through [`Outside`].

use super::*;

// ---- PackStore ---------------------------------------------------------------------

impl PackStore for LibraryStore {
    fn match_known_device(&self, name: &str, guid: &str) -> Option<KnownDevice> {
        self.match_known(name, guid).map(|r| KnownDevice {
            name: r.name,
            guid: r.guid,
            connected: r.connected,
        })
    }

    fn live_devices(&self) -> Vec<LiveDevice> {
        self.outside.live().into_iter().map(|d| d.live).collect()
    }

    fn unplugged_limits(&self, guid: &str) -> Option<Controls> {
        let stored = self.stored_controls(guid)?;
        let set = |ids: &[u32]| ids.iter().map(|n| i64::from(*n)).collect();
        let mut out = Controls::new();
        out.insert("button".into(), set(&stored.buttons));
        out.insert("axis".into(), set(&stored.axes));
        out.insert("hat".into(), set(&stored.hats));
        Some(out)
    }

    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.file_for(name, guid)
    }

    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        self.ensure(name, guid)
    }

    fn damage_of(&self, path: &Path) -> String {
        module_file_io::damage_reason(path)
    }

    fn damage_state(&self, path: &Path) -> module_file_io::DamageState {
        module_file_io::damage_state(path)
    }

    fn replace(&self, path: &Path, data: &[u8], who: &str, force: bool) -> io::Result<()> {
        self.replace_file(path, data, who, force)
    }

    fn delete_path(&self, path: &Path) -> io::Result<()> {
        self.host.store().delete_path(path, WHO)
    }

    fn put_picture_at(&self, dest: &Path, data: &[u8]) -> io::Result<()> {
        LibraryStore::put_picture_at(self, dest, data)
    }

    /// The kept file's date: year-month-day, then the time (`2026-12-14_12_45_08`).
    fn archive_stamp(&self) -> String {
        let m = self.outside.moment();
        format!(
            "{:04}-{:02}-{:02}_{:02}_{:02}_{:02}",
            m.year,
            m.month.clamp(1, 12),
            m.day,
            m.hour,
            m.minute,
            m.second
        )
    }

    fn folder_name_for(&self, shown: &str) -> String {
        folder_name_for(shown)
    }

    fn device_kind(&self, guid: &str, name: &str) -> String {
        kind_of(&self.ctx(), guid, name).to_owned()
    }

    fn photo_key_matches(&self, data: &[u8], doc: &Doc, base: &Path) -> bool {
        let key = pictures::png_text(data, DEVICE_PHOTO_KEY);
        !key.is_empty() && key == self.background_key(&Value::Object(doc.clone()), base)
    }

    fn write_device_photo(&self, base: &Path, data: &[u8]) -> io::Result<()> {
        module_pictures::write_device_photo_file(self.host.store(), base, data).map_err(io_of)
    }

    fn known_devices(&self) -> Vec<KnownDevice> {
        let row = |r: KnownRow| KnownDevice {
            name: r.name,
            guid: r.guid,
            connected: r.connected,
        };
        self.known_devices().into_iter().map(row).collect()
    }

    fn makes_device_photo(&self, doc: &Doc) -> bool {
        self.makes_photo(&Value::Object(doc.clone()), None)
    }

    fn stage_images(&self, files: &Pictures) -> HashMap<String, String> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        self.drop_preview();
        let folder = std::env::temp_dir().join(format!(
            "{}{}-{}",
            super::PACK_TEMP,
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = fs::create_dir_all(&folder);
        *lock(&self.preview) = Some(folder.clone());
        let mut urls = HashMap::new();
        for (name, data) in files.iter() {
            if name.replace('\\', "/").contains('/') {
                continue;
            }
            let dest = folder.join(device_pack::safe_picture_name(name, name));
            // The one shared save (01 S242).
            if module_file_io::write_bytes(&dest, data, self.host.store().clock()).is_err() {
                continue;
            }
            let uri = as_uri(&dest);
            urls.insert(name.clone(), uri.clone());
            let plain = name.rsplit(['/', '\\']).next().unwrap_or(name).to_owned();
            urls.insert(plain, uri);
        }
        urls
    }

    fn id_key(&self, name: &str, guid: &str) -> String {
        self.ctx().id_key(name, guid)
    }

    fn dir_of_id(&self, key: &str) -> Option<PathBuf> {
        let folders = modules::read_folders(&self.folder);
        modules::dir_of_id(&folders, key).map(|f| f.path.clone())
    }

    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.dir_for(name, guid)
    }

    fn shown_name_of(&self, name: &str, guid: &str) -> String {
        self.ctx().shown_name_of(name, guid)
    }

    fn existing_device_folder(&self, name: &str, guid: &str, key: &str) -> Option<PathBuf> {
        if !stored_guid_key(guid).is_empty() {
            return PackStore::dir_of_id(self, key);
        }
        Some(self.dir_for(name, guid))
    }

    fn new_device_folder(
        &self,
        name: &str,
        guid: &str,
        key: &str,
        existing: Option<&Path>,
    ) -> io::Result<(PathBuf, Option<PathBuf>)> {
        if let Some(found) = existing.filter(|p| p.is_dir()) {
            return Ok((found.to_path_buf(), None));
        }
        if stored_guid_key(guid).is_empty() {
            let created = existing.is_none_or(|p| !p.is_dir());
            let base = self.ensure(name, guid)?;
            let made = created.then(|| base.clone());
            return Ok((base, made));
        }
        let folders = modules::read_folders(&self.folder);
        let unique = modules::unique_name(&folders, &folder_name_for(name), key, None);
        let base = self.folder.join(unique);
        fs::create_dir_all(&base)?;
        self.host
            .store()
            .write_id(&base, key, name)
            .map_err(io_of)?;
        // The stick may now be "<name> (N)" (02 S13, 03 S132): the device list owner is told.
        self.host.store().hooks().folder_made(name, guid);
        Ok((base.clone(), Some(base)))
    }

    fn write_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.host.write_file(path, data).map_err(io_of)
    }

    fn dirs_changed(&self) {
        self.host.store().hooks().dirs_changed();
    }

    fn folder_gone(&self, key: &str) {
        self.host.store().hooks().folder_gone(key);
    }
}

// ---- PackWorld: the Logical Device, OSC and the drivers, through [`Outside`] ------------

impl PackWorld for LibraryStore {
    fn logical_by_uid(&self, uid: &str) -> bool {
        self.outside.world().logical_by_uid(uid)
    }
    fn logical_exists(&self, kind: gremlin_core::event::InputType, number: i64) -> bool {
        self.outside.world().logical_exists(kind, number)
    }
    fn logical_create(
        &self,
        kind: gremlin_core::event::InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        self.outside.world().logical_create(kind, number, uid)
    }
    fn logical_remove(&self, uid: &str) {
        self.outside.world().logical_remove(uid);
    }
    fn logical_save(&self) -> Result<(), String> {
        self.outside.world().logical_save()
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        kind: gremlin_core::event::InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        self.outside.world().osc_resolve(uid, kind, number)
    }
    fn osc_create(&self, row: &Doc) -> Option<String> {
        self.outside.world().osc_create(row)
    }
    fn osc_save(&self) -> Result<(), String> {
        self.outside.world().osc_save()
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(gremlin_core::event::InputType, i64)> {
        self.outside.world().logical_ident_of_uid(uid)
    }
    fn logical_delete(&self, kind: gremlin_core::event::InputType, number: i64) {
        self.outside.world().logical_delete(kind, number);
    }
    fn osc_row_of_uid(&self, uid: &str) -> Option<(OscIdent, String)> {
        self.outside.world().osc_row_of_uid(uid)
    }
    fn osc_delete(&self, uid: &str) {
        self.outside.world().osc_delete(uid);
    }
    fn osc_targets(&self) -> Vec<Doc> {
        self.outside.world().osc_targets()
    }
    fn osc_target_add(&self, target: &Doc) -> Result<(), String> {
        self.outside.world().osc_target_add(target)
    }
    fn osc_target_remove(&self, id: &str) {
        self.outside.world().osc_target_remove(id);
    }
    fn vjoy_driver_problem(&self) -> (String, String) {
        self.outside.world().vjoy_driver_problem()
    }
    fn vjoy_exists(&self, number: i64) -> bool {
        self.outside.world().vjoy_exists(number)
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        self.outside.world().xbox_driver_problem()
    }
    fn key_label(&self, ident: &str) -> String {
        self.outside.world().key_label(ident)
    }
}
