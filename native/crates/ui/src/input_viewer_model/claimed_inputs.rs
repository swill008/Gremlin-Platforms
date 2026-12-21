// SPDX-License-Identifier: GPL-3.0-only

//! `ModuleClaimedInputModel`: the controls an input module passes.

use super::*;

// ---- ModuleClaimedInputModel ----

/// Names a claimed model to the program, which keeps the device it read for each.
static OWNERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Rust state behind `ModuleClaimedInputModel`.
pub struct ModuleClaimedInputModelRust {
    list: Arc<Mutex<claimed::ClaimedList>>,
}

impl Default for ModuleClaimedInputModelRust {
    fn default() -> Self {
        let owner = OWNERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            list: Arc::new(Mutex::new(claimed::ClaimedList::new(owner))),
        }
    }
}

impl Drop for ModuleClaimedInputModelRust {
    fn drop(&mut self) {
        // No backend call here: the owner goes on a list the next backend call works off.
        let owner = self.list.lock().unwrap_or_else(|e| e.into_inner()).owner();
        win::owner_dropped(owner);
    }
}

impl cxx_qt::Initialize for qobject::ModuleClaimedInputModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_claimed(&self);
    }
}

fn claimed_with<R>(
    list: &Mutex<claimed::ClaimedList>,
    f: impl FnOnce(&claimed::ClaimedList) -> R,
) -> R {
    f(&list.lock().unwrap_or_else(|e| e.into_inner()))
}

impl qobject::ModuleClaimedInputModel {
    pub(super) fn get_guid(&self) -> QString {
        claimed_with(&self.list, |l| QString::from(l.guid()))
    }

    pub(super) fn get_device_name(&self) -> QString {
        claimed_with(&self.list, |l| QString::from(l.device_name()))
    }

    pub(super) fn get_count(&self) -> i32 {
        claimed_with(&self.list, |l| l.count() as i32)
    }

    pub(super) fn get_not_claimed_count(&self) -> i32 {
        claimed_with(&self.list, |l| l.not_claimed().len() as i32)
    }

    pub(super) fn get_not_claimed_title(&self) -> QString {
        claimed_with(&self.list, |l| {
            QString::from(l.not_claimed_title().as_str())
        })
    }

    pub(super) fn not_claimed_label_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            let at = usize::try_from(row)
                .ok()
                .and_then(|i| l.not_claimed().get(i));
            QString::from(at.map_or("", |n| n.label.as_str()))
        })
    }

    pub(super) fn not_claimed_tip_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            let at = usize::try_from(row)
                .ok()
                .and_then(|i| l.not_claimed().get(i));
            QString::from(at.map_or("", |n| n.tip.as_str()))
        })
    }

    pub(super) fn claim_not_claimed(self: Pin<&mut Self>) -> bool {
        let Some(be) = backend() else { return false };
        let list = self.list.clone();
        let mut me = self;
        claimed::claim_not_claimed(&list, be.as_ref(), &mut |n| me.as_mut().note(n))
    }

    pub(super) fn has_device(&self) -> bool {
        claimed_with(&self.list, claimed::ClaimedList::has_device)
    }

    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        claimed_with(&self.list, |l| l.count() as i32)
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(be) = backend() else {
            return QVariant::default();
        };
        // No lock is held while the backend describes the row.
        let Some(row) = row_of(index.row()) else {
            return QVariant::default();
        };
        match claimed_with(&self.list, |l| l.plan(row, role)) {
            claimed::Plan::None => QVariant::default(),
            claimed::Plan::Cell(cell) => variant(Some(cell)),
            claimed::Plan::Describe {
                owner,
                guid,
                kind,
                hw_id,
                mode,
            } => variant(Some(Cell::Text(
                be.description(owner, &guid, &kind, hw_id, &mode),
            ))),
        }
    }

    pub(super) fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(claimed::ROLE_NAME, QByteArray::from("name"));
        roles.insert(claimed::ROLE_DESCRIPTION, QByteArray::from("description"));
        roles.insert(claimed::ROLE_KIND, QByteArray::from("kind"));
        roles.insert(claimed::ROLE_HW_ID, QByteArray::from("hwId"));
        roles
    }

    /// One thing happened in a step, at the point it happened.
    fn note(mut self: Pin<&mut Self>, note: claimed::Note) {
        match note {
            claimed::Note::BeginReset => self.as_mut().begin_reset_model(),
            claimed::Note::EndReset => self.as_mut().end_reset_model(),
            claimed::Note::Count => self.as_mut().count_changed(),
            claimed::Note::Guid => self.as_mut().guid_changed(),
            claimed::Note::DeviceName => self.as_mut().device_name_changed(),
            claimed::Note::Data => {
                let count = self.get_count();
                let first = self.index(0, 0, &QModelIndex::default());
                let last = self.index(count - 1, 0, &QModelIndex::default());
                self.as_mut()
                    .data_changed(&first, &last, &QList::<i32>::default());
            }
        }
    }

    pub(super) fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::set_guid(&list, be.as_ref(), &guid.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    pub(super) fn set_device_name(self: Pin<&mut Self>, name: &QString) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::set_device_name(&list, be.as_ref(), &name.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    pub(super) fn set_mode(self: Pin<&mut Self>, mode: &QString) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::set_mode(&list, be.as_ref(), &mode.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    pub(super) fn reload(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::reload(&list, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    pub(super) fn refresh_one(self: Pin<&mut Self>, _index: i32) {
        let list = self.list.clone();
        let mut me = self;
        claimed::refresh_one(&list, &mut |n| me.as_mut().note(n));
    }

    pub(super) fn device_list_changed(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let list = self.list.clone();
        let mut me = self;
        claimed::device_list_changed(&list, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    pub(super) fn device_index_at(&self, row: i32) -> i32 {
        claimed_with(&self.list, |l| l.device_index_at(i64::from(row)) as i32)
    }

    pub(super) fn kind_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            QString::from(l.kind_at(i64::from(row)).as_str())
        })
    }

    pub(super) fn hw_id_at(&self, row: i32) -> i32 {
        claimed_with(&self.list, |l| l.hw_id_at(i64::from(row)) as i32)
    }

    pub(super) fn name_at(&self, row: i32) -> QString {
        claimed_with(&self.list, |l| {
            QString::from(l.name_at(i64::from(row)).as_str())
        })
    }
}
