// SPDX-License-Identifier: GPL-3.0-only

//! `InputItemModel` and `InputItemBindingModel`: an input's bindings (rules in
//! [`crate::profile_qml::bindings`]).

use super::*;

// ---- InputItemModel -----------------------------------------------------------------------

/// Rust state behind `InputItemModel`: one binding model per binding (by its start),
/// reused while the binding stays (GL-254, 05 RB18).
#[derive(Default)]
pub struct InputItemModelRust {
    st: Option<InputItem>,
    children: RefCell<Vec<(String, usize)>>,
}

impl cxx_qt::Initialize for qobject::InputItemModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::InputItem(item, index)) = take_init() {
            self.as_mut().rust_mut().st = Some(InputItem::new(item, index));
        }
    }
}

impl qobject::InputItemModel {
    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        match (&self.st, port()) {
            (Some(item), Some(p)) => count(item.row_count(p.as_ref())),
            _ => 0,
        }
    }

    /// The binding model of a row: made once per binding.
    pub(super) fn data(&self, index: &QModelIndex, _role: i32) -> QVariant {
        let (Some(row), Some(p), Some(item)) = (row_of(index), port(), self.st.as_ref()) else {
            return QVariant::default();
        };
        let roots = item.roots(p.as_ref());
        let Some(root) = roots.get(row).cloned() else {
            return QVariant::default();
        };
        if let Some((_, address)) = self.children.borrow().iter().find(|(r, _)| *r == root) {
            return qobject::profile_object_variant(*address);
        }
        let me = qobject::profile_address_input_item(self);
        let at = BindingAt {
            item: item.item().clone(),
            root: root.clone(),
        };
        let made = make_child(
            "InputItemBindingModel",
            me,
            Init::Binding(at, Some(item.enumeration_index())),
        );
        let mut children = self.children.borrow_mut();
        // Bindings no longer on this input let go of their models (they stay children).
        children.retain(|(r, _)| roots.contains(r));
        children.push((root, made));
        qobject::profile_object_variant(made)
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        // A fake role so the delegate has `modelData`.
        roles(&["fake"])
    }

    pub(super) fn delete_action_sequence(mut self: Pin<&mut Self>, binding: &QVariant) {
        let (Some(item), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        let address = qobject::profile_object_address(binding);
        let Some(root) = self
            .children
            .borrow()
            .iter()
            .find(|(_, a)| *a == address)
            .map(|(r, _)| r.clone())
        else {
            return;
        };
        let Some(row) = item.delete_row(p.as_ref(), &root) else {
            return;
        };
        let at = count(row);
        self.as_mut()
            .begin_remove_rows(&QModelIndex::default(), at, at);
        let result = item.delete(p.as_ref(), row);
        self.as_mut().end_remove_rows();
        match result {
            Ok(outs) => replay(outs, |_| {}),
            Err(e) => raised("deleteActionSequnce", &e),
        }
    }

    pub(super) fn drop_action(
        mut self: Pin<&mut Self>,
        source: &QString,
        target: &QString,
        method: &QString,
    ) {
        let (Some(item), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        let Some(mv) = item.plan_drop(
            p.as_ref(),
            &source.to_string(),
            &target.to_string(),
            &method.to_string(),
        ) else {
            return;
        };
        let none = QModelIndex::default();
        if !self.as_mut().begin_move_rows(
            &none,
            count(mv.source),
            count(mv.source),
            &none,
            count(mv.destination),
        ) {
            return;
        }
        let result = item.apply_drop(p.as_ref(), mv);
        self.as_mut().end_move_rows();
        if let Err(e) = result {
            raised("dropAction", &e);
        }
    }
}

// ---- InputItemBindingModel ----------------------------------------------------------------

/// Rust state behind `InputItemBindingModel`.
#[derive(Default)]
pub struct InputItemBindingModelRust {
    st: Option<ItemBinding>,
    virtual_button: usize,
    /// This model's own address.
    me: usize,
    /// True for the control box dialog's model (it owns a hold and is registered).
    held: bool,
}

impl Drop for InputItemBindingModelRust {
    fn drop(&mut self) {
        if self.held {
            let me = self.me;
            let flag = HELD_MODELS.with(|h| {
                let mut h = h.borrow_mut();
                let flag = h
                    .iter()
                    .find(|m| m.address == me)
                    .and_then(|m| m.flag.clone());
                h.retain(|m| m.address != me);
                flag
            });
            if let Some(flag) = flag {
                flag.store(false, Ordering::SeqCst);
            }
        }
    }
}

impl cxx_qt::Initialize for qobject::InputItemBindingModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let init = take_init();
        let held = matches!(init, Some(Init::HeldBinding(..)));
        if let Some(Init::Binding(at, index) | Init::HeldBinding(at, index)) = init {
            let me = qobject::profile_address_binding(&self);
            let st = if held {
                ItemBinding::held(at.clone(), index)
            } else {
                ItemBinding::new(at.clone(), index)
            };
            // The virtual button model shares this model's hold.
            let hold = st.hold().cloned();
            if let Some(hold) = &hold {
                HELD_MODELS.with(|h| {
                    h.borrow_mut().push(HeldModel {
                        address: me,
                        hold: hold.clone(),
                        flag: None,
                    });
                });
            }
            let vb = make_child(
                "VirtualButtonModel",
                me,
                Init::VirtualButton(at.clone(), hold),
            );
            let mut state = self.as_mut().rust_mut();
            state.held = held;
            state.st = Some(st);
            state.virtual_button = vb;
            state.me = me;
        }
        qobject::profile_follow_binding(&self);
    }
}

impl qobject::InputItemBindingModel {
    pub(super) fn get_behavior(&self) -> QString {
        match (&self.st, port()) {
            (Some(b), Some(p)) => QString::from(b.behavior(p.as_ref()).as_str()),
            _ => QString::default(),
        }
    }

    pub(super) fn set_behavior(mut self: Pin<&mut Self>, value: &QString) {
        let (Some(b), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        match b.set_behavior(p.as_ref(), &value.to_string()) {
            Ok(outs) => {
                if let Some(hold) = b.hold() {
                    report_held(hold);
                }
                replay(outs, |_| self.as_mut().behavior_changed())
            }
            Err(e) => raised("behavior", &e),
        }
    }

    pub(super) fn get_input_type(&self) -> QString {
        match (&self.st, port()) {
            (Some(b), Some(p)) => QString::from(b.input_type(p.as_ref()).as_str()),
            _ => QString::default(),
        }
    }

    pub(super) fn get_virtual_button(&self) -> *mut cxx_qt::QObject {
        self.virtual_button as *mut cxx_qt::QObject
    }

    pub(super) fn get_note(&self) -> QString {
        match (&self.st, port()) {
            (Some(b), Some(p)) => QString::from(b.note(p.as_ref()).as_str()),
            _ => QString::default(),
        }
    }

    pub(super) fn get_refusal(&self) -> QString {
        match (&self.st, port()) {
            (Some(b), Some(p)) => QString::from(b.refusal(p.as_ref()).as_str()),
            _ => QString::default(),
        }
    }

    pub(super) fn set_note(mut self: Pin<&mut Self>, value: &QString) {
        let (Some(b), Some(p)) = (self.st.clone(), port()) else {
            return;
        };
        match b.set_note(p.as_ref(), &value.to_string()) {
            Ok(outs) => {
                if let Some(hold) = b.hold() {
                    report_held(hold);
                }
                replay(outs, |_| self.as_mut().note_changed())
            }
            Err(e) => raised("note", &e),
        }
    }

    pub(super) fn get_user_feedback(&self) -> QList<QVariant> {
        let mut out = QList::<QVariant>::default();
        if let (Some(b), Some(p)) = (&self.st, port()) {
            for f in b.user_feedback(p.as_ref()) {
                let mut map = VariantMap::default();
                map.insert(
                    QString::from("type"),
                    QVariant::from(&i32::try_from(f.kind.value()).unwrap_or(0)),
                );
                map.insert(QString::from("message"), text(&f.message));
                out.append(QVariant::from(&map));
            }
        }
        out
    }

    pub(super) fn action_count(&self) -> i32 {
        match (&self.st, port()) {
            (Some(b), Some(_)) => port().map_or(0, |p| b.action_count(p.as_ref())),
            _ => 0,
        }
    }

    pub(super) fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, index: i32) {
        if name.to_string() != "inputItemChanged" {
            return;
        }
        let now = gremlin_core::clock::program().monotonic();
        let outs = match self.as_mut().rust_mut().st.as_mut() {
            Some(b) => b.on_input_item_changed(index, now),
            None => return,
        };
        self.as_mut().refusal_changed();
        replay(outs, |_| self.as_mut().user_feedback_changed());
    }
}
