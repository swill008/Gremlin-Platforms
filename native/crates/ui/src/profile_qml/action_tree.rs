// SPDX-License-Identifier: GPL-3.0-only

//! The binding model's action tree (`InputItemBindingModel` in `gremlin/ui/profile.py`:
//! `_create_action_models`, `sync_data`, `move_action`, `can_move_action`,
//! `remove_action`, `get_child_actions`, `is_last_action_in_container`) over the open
//! profile, through the port. The tree itself is `gremlin_core::action_tree`; this adds
//! the edit lock (`_edit_refused`), the profile lock and the binding's `rootActionChanged`.
//!
//! As Python, the tree is kept between edits and built again only by `sync_data` and by
//! the edits that do (an outside change of the profile is seen at the next one).

use gremlin_core::action_tree::{self, ActionTree, Insertion};

use super::bindings::BindingAt;
use super::{edit_refused, with_open, Out, ProfilePort, SlotError};

/// One binding's action tree.
#[derive(Debug, Clone)]
pub struct BindingTree {
    at: BindingAt,
    tree: ActionTree,
}

fn slot(e: &gremlin_core::error::GremlinError) -> SlotError {
    SlotError::gremlin(e)
}

impl BindingTree {
    /// The tree of the binding `at` as the profile holds it now (empty without a profile).
    pub fn new(port: &dyn ProfilePort, at: BindingAt) -> Self {
        let tree = with_open(port, |m| ActionTree::build(m, &at.root))
            .unwrap_or_else(|| ActionTree::build(&Default::default(), &at.root));
        Self { at, tree }
    }

    pub fn at(&self) -> &BindingAt {
        &self.at
    }

    pub fn tree(&self) -> &ActionTree {
        &self.tree
    }

    /// `sync_data()`: the tree built again, then `rootActionChanged`.
    pub fn sync_data(&mut self, port: &dyn ProfilePort) -> Vec<Out> {
        let tree = &mut self.tree;
        with_open(port, |m| tree.rebuild(m));
        vec![Out::Signal("rootActionChanged")]
    }

    /// `can_move_action(source, target, container)`.
    pub fn can_move(
        &self,
        port: &dyn ProfilePort,
        source: i64,
        target: i64,
        container: Option<&str>,
    ) -> bool {
        with_open(port, |m| self.tree.can_move(m, source, target, container)).unwrap_or(false)
    }

    /// `move_action(source, target, container)`: refused while the profile runs; nothing
    /// (and no signal) when it can't move; else moved, the tree built again,
    /// `rootActionChanged`.
    pub fn move_action(
        &mut self,
        port: &dyn ProfilePort,
        source: i64,
        target: i64,
        container: Option<&str>,
    ) -> Result<Vec<Out>, SlotError> {
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        let tree = &mut self.tree;
        let moved = with_open(port, |m| {
            if !tree.can_move(m, source, target, container) {
                return Ok(false);
            }
            tree.move_action(m, source, target, container)
                .map(|()| true)
        })
        .unwrap_or(Ok(false))
        .map_err(|e| slot(&e))?;
        Ok(if moved {
            vec![Out::Signal("rootActionChanged")]
        } else {
            Vec::new()
        })
    }

    /// `remove_action(index)`: the action leaves its container and, unless used elsewhere,
    /// the library; the tree built again, `rootActionChanged`. The root can't be removed
    /// (Python's "No action with sequence index None exists").
    pub fn remove_action(
        &mut self,
        port: &dyn ProfilePort,
        sidx: i64,
    ) -> Result<Vec<Out>, SlotError> {
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        let index = usize::try_from(sidx).map_err(|_| SlotError {
            class: "KeyError",
            text: sidx.to_string(),
        })?;
        let tree = &mut self.tree;
        with_open(port, |m| tree.remove_action(m, index, true, true))
            .unwrap_or(Ok(()))
            .map_err(|e| slot(&e))?;
        Ok(vec![Out::Signal("rootActionChanged")])
    }

    /// `data.insert_action(child, selector)` on the action at `sidx` (an editor's
    /// `appendAction`, after `library.create`): at the end of the container. The tree is not
    /// built again here (Python's `sync_data` follows).
    pub fn insert_action(
        &self,
        port: &dyn ProfilePort,
        sidx: usize,
        child: &str,
        selector: &str,
    ) -> Result<(), SlotError> {
        // Python's `append_action` was one of the six `_edit_refused` places.
        if edit_refused(port) {
            return Ok(());
        }
        let parent = self.tree.node(sidx).map_err(|e| slot(&e))?.action.clone();
        with_open(port, |m| {
            action_tree::insert_action(m, &parent, child, selector, Insertion::Append, None)
        })
        .unwrap_or(Ok(()))
        .map_err(|e| slot(&e))
    }

    /// `get_child_actions(index, container)`: the nodes' sequence indices.
    pub fn child_actions(&self, sidx: usize, container: &str) -> Vec<usize> {
        self.tree.child_actions(sidx, container)
    }

    /// `is_last_action_in_container(index)`; the root raises `AttributeError` in Python.
    pub fn is_last_in_container(&self, sidx: usize) -> Result<bool, SlotError> {
        self.tree
            .is_last_in_container(sidx)
            .map_err(|text| SlotError {
                class: "AttributeError",
                text,
            })
    }
}

#[cfg(test)]
mod tests;
