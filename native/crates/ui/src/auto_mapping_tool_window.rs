// SPDX-License-Identifier: GPL-3.0-only

//! Tools > Mapping > Auto Mapping Tool, the two module lists (08 S90, S91; moved from
//! `gremlin/ui/auto_mapping_tool_modules.py`): the input modules and the vJoy output modules the
//! tool offers, one row each with the roles `name`, `slug`, `guid` and `vjoyId`.
//!
//! No Qt. Which modules are listed (the claimed input modules of the registry collapsed to one
//! per device, the vJoy output modules of the output layer) stays with the module owner in
//! Python (`gremlin.modules.auto_mapping_tool.input_modules` / `output_modules`, page 03): they
//! read the module registry, the module files and the device list. The lists reach it through
//! [`AutoMappingBackend`]. What a role shows, and a reload, are here (`tests.rs` checks them
//! against the real Python model).

use std::sync::{Arc, Mutex};

/// The roles, in the order of their ids (`UserRole + 1 + index`).
pub const ROLES: [&str; 4] = ["name", "slug", "guid", "vjoyId"];

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// The role id of a role name.
pub fn role_id(name: &str) -> Option<i32> {
    ROLES
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// One row as the module owner gives it (`guid` and `vjoyId` may be missing or empty).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawRow {
    pub name: String,
    pub slug: String,
    pub guid: Option<String>,
    pub vjoy_id: Option<i64>,
}

/// What a role gives for a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Int(i64),
}

/// Which list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `input_modules()`
    Input,
    /// `output_modules()`
    Output,
}

/// What the lists need from the module owner (Python's `gremlin.modules.auto_mapping_tool`).
pub trait AutoMappingBackend: Send + Sync {
    /// The rows of one list; `Err` carries the text of the exception the loader raised.
    fn modules(&self, kind: Kind) -> Result<Vec<RawRow>, String>;
}

static BACKEND: Mutex<Option<Arc<dyn AutoMappingBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn AutoMappingBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn AutoMappingBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// One list (`_SlugListModel`).
#[derive(Debug, Clone)]
pub struct ModuleList {
    kind: Kind,
    rows: Vec<RawRow>,
}

impl ModuleList {
    /// An empty list.
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            rows: Vec::new(),
        }
    }

    /// Reads the rows again (`reload`). A loader that raised leaves the rows as they were; the
    /// error text comes back (RUST-H8-SLOT-RAISE: a Rust slot cannot raise into Python).
    pub fn reload(&mut self, backend: &dyn AutoMappingBackend) -> Result<(), String> {
        self.rows = backend.modules(self.kind)?;
        Ok(())
    }

    /// `rowCount`.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The `count` property.
    pub fn count(&self) -> i32 {
        i32::try_from(self.rows.len()).unwrap_or(i32::MAX)
    }

    /// `data`: nothing for a row out of range or a role the list does not have.
    pub fn data(&self, row: usize, role: i32) -> Option<Cell> {
        let row = self.rows.get(row)?;
        let name = *ROLES.get(usize::try_from(role - USER_ROLE - 1).ok()?)?;
        Some(match name {
            "name" => Cell::Text(row.name.clone()),
            "slug" => Cell::Text(row.slug.clone()),
            // `row.get("guid") or ""`
            "guid" => Cell::Text(row.guid.clone().unwrap_or_default()),
            // `int(row.get("vjoyId") or 0)`
            _ => Cell::Int(row.vjoy_id.unwrap_or(0)),
        })
    }
}

#[cfg(test)]
mod tests;
