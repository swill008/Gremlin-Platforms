// SPDX-License-Identifier: GPL-3.0-only

//! `InputItemModel` and `InputItemBindingModel`: an input's bindings (rules in
//! [`crate::profile_qml::bindings`]).

use super::*;

// ---- InputItemModel -----------------------------------------------------------------------

/// Rust state behind `InputItemModel`: one binding model per binding (by its root action),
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

    /// The binding model of a row (`_binding_model`): made once per binding.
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
    /// This model's own address (its action-tree editors are its children).
    me: usize,
}

impl Drop for InputItemBindingModelRust {
    fn drop(&mut self) {
        if self.me != 0 {
            crate::action_tree_editors::detach(self.me);
        }
    }
}

impl cxx_qt::Initialize for qobject::InputItemBindingModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::Binding(at, index)) = take_init() {
            let me = qobject::profile_address_binding(&self);
            let vb = make_child("VirtualButtonModel", me, Init::VirtualButton(at.clone()));
            crate::action_tree_editors::attach(me, at.clone(), i64::from(index.unwrap_or(0)));
            let mut state = self.as_mut().rust_mut();
            state.st = Some(ItemBinding::new(at, index));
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
                if !outs.is_empty() {
                    // The tree changed: its editors are made again first (Python
                    // `_create_action_models` ran before the signals).
                    if let Some(backend) = crate::action_editor_backend::installed() {
                        backend.sync_tree(b.at());
                    }
                    crate::action_tree_editors::remake(self.me);
                }
                replay(outs, |name| match name {
                    "behaviorChanged" => self.as_mut().behavior_changed(),
                    _ => self.as_mut().root_action_changed(),
                })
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

    /// The root action's editor object (`action_tree_editors`: one editor per node of the
    /// binding's tree, made on first read; null without an editor backend).
    pub(super) fn get_root_action(&self) -> *mut cxx_qt::QObject {
        crate::action_tree_editors::root_editor(self.me) as *mut cxx_qt::QObject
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
        replay(outs, |_| self.as_mut().user_feedback_changed());
    }
}
