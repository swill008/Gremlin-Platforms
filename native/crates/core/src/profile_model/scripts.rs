// SPDX-License-Identifier: GPL-3.0-only

//! Editing the profile's scripts (Python `ScriptManager`: `add_script`, `remove_script`,
//! `rename_script`, `index_of`, the default name and the (path, name) order). A script is
//! its `<script>` element: `id`, the `path` and `name` properties, and one `<variable>` per
//! setting the script defines. Reading a script's file for its settings, and running it, is
//! the scripting crate's job: it hands the settings in as `<variable>` elements.

use crate::error::{GremlinError, Result};
use crate::profile_xml::{Element, Node};

use super::{actions, ProfileModel};

/// One script of the profile (Python `Script`: its id, resolved path and name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptInfo {
    pub id: String,
    /// Python `Script.path`: absolute (a relative saved path is under the scripts folder).
    pub path: String,
    pub name: String,
}

/// True for a Windows absolute path (drive and root, or UNC).
fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
        || path.starts_with("\\\\")
        || path.starts_with("//")
}

/// Python `str(Path(text))` for the paths scripts use: backslashes, no repeated or
/// trailing separators.
fn tidy(path: &str) -> String {
    let unc = path.starts_with("\\\\") || path.starts_with("//");
    let slashed = path.replace('/', "\\");
    let mut parts: Vec<&str> = slashed.split('\\').filter(|p| !p.is_empty()).collect();
    parts.retain(|p| *p != ".");
    let joined = parts.join("\\");
    let joined = if unc {
        format!("\\\\{joined}")
    } else if slashed.starts_with('\\') && !slashed.contains(':') {
        format!("\\{joined}")
    } else {
        joined
    };
    if joined.len() == 2 && joined.ends_with(':') && slashed.len() > 2 {
        format!("{joined}\\")
    } else {
        joined
    }
}

/// Windows path order and equality: parts, folded.
fn path_key(path: &str) -> Vec<String> {
    tidy(path).split('\\').map(str::to_lowercase).collect()
}

fn property_node<'a>(script: &'a Element, name: &str) -> Option<&'a Element> {
    script
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
}

fn property_text(script: &Element, name: &str) -> String {
    property_node(script, name)
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap_or_default()
}

fn property(kind: &str, name: &str, value: &str) -> Node {
    Node::Element(actions::property(kind, name, value))
}

impl ProfileModel {
    /// The scripts folder (Python `util.scripts_dir()`): relative script paths are under it,
    /// and a script inside it is saved with a relative path (D-04-S86-RELATIVE).
    pub fn set_scripts_dir(&mut self, dir: Option<String>) {
        self.scripts_dir = dir;
    }

    /// Python `_resolve_path`.
    fn resolve_script_path(&self, path: &str) -> String {
        match &self.scripts_dir {
            Some(dir) if !is_absolute(path) => tidy(&format!("{dir}\\{path}")),
            _ => tidy(path),
        }
    }

    /// Python `_saved_path`: relative to the scripts folder when inside it.
    fn saved_script_path(&self, path: &str) -> String {
        let full = tidy(path);
        if let Some(dir) = &self.scripts_dir {
            let base = path_key(dir);
            let parts: Vec<&str> = full.split('\\').collect();
            if parts.len() > base.len()
                && parts
                    .iter()
                    .zip(&base)
                    .all(|(part, folded)| part.to_lowercase() == *folded)
            {
                return parts[base.len()..].join("\\");
            }
        }
        full
    }

    fn scripts_mut(&mut self) -> &mut Vec<Node> {
        &mut self.doc.scripts.children
    }

    fn script_nodes(&self) -> impl Iterator<Item = &Element> {
        self.doc.scripts.elements().filter(|e| e.tag == "script")
    }

    /// Python `ScriptManager.scripts`.
    pub fn scripts(&self) -> Vec<ScriptInfo> {
        self.script_nodes()
            .map(|s| ScriptInfo {
                id: s.attribute("id").unwrap_or_default().to_owned(),
                path: self.resolve_script_path(&property_text(s, "path")),
                name: property_text(s, "name"),
            })
            .collect()
    }

    /// Python `_find_instance`: the path is compared as given (a relative one matches no
    /// script, whose paths are resolved).
    fn script_index(&self, path: &str, name: &str) -> Option<usize> {
        let wanted = path_key(path);
        self.doc
            .scripts
            .children
            .iter()
            .enumerate()
            .filter_map(|(i, n)| match n {
                Node::Element(e) if e.tag == "script" => Some((i, e)),
                _ => None,
            })
            .find(|(_, s)| {
                path_key(&self.resolve_script_path(&property_text(s, "path"))) == wanted
                    && property_text(s, "name") == name
            })
            .map(|(i, _)| i)
    }

    /// Python `ScriptManager._default_name`: "Instance n" for a script file not named yet.
    fn default_script_name(&self, path: &str) -> Result<String> {
        // As given: a relative path matches none of the (resolved) scripts' paths.
        let wanted = path_key(path);
        let names: Vec<String> = self
            .scripts()
            .into_iter()
            .filter(|s| path_key(&s.path) == wanted)
            .map(|s| s.name)
            .collect();
        for i in 0..=names.len() {
            let candidate = format!("Instance {}", i + 1);
            if !names.contains(&candidate) {
                return Ok(candidate);
            }
        }
        Err(GremlinError::gremlin(format!(
            "Unablle to find a valid default name for {path}"
        )))
    }

    /// Python's `self._scripts.sort(key=lambda s: (s.path, s.name))`; stable.
    fn sort_scripts(&mut self) {
        let mut scripts: Vec<(Vec<String>, String, Node)> = Vec::new();
        let mut others: Vec<Node> = Vec::new();
        for node in std::mem::take(&mut self.doc.scripts.children) {
            match &node {
                Node::Element(e) if e.tag == "script" => {
                    let key = path_key(&self.resolve_script_path(&property_text(e, "path")));
                    let name = property_text(e, "name");
                    scripts.push((key, name, node));
                }
                _ => others.push(node),
            }
        }
        scripts.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        self.doc.scripts.children = scripts.into_iter().map(|s| s.2).collect();
        self.doc.scripts.children.extend(others);
    }

    /// Python `ScriptManager.add_script`: a new script of this file, named "Instance n";
    /// `variables` are the `<variable>` elements of the settings the script file defines
    /// (the scripting crate reads them from the file). Returns the new script's id.
    ///
    /// # Errors
    /// No free default name.
    pub fn add_script(&mut self, path: &str, variables: Vec<Element>) -> Result<String> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        self.note_edit();
        let resolved = self.resolve_script_path(path);
        let name = self.default_script_name(path)?;
        let id = (self.new_id)();
        let mut script = Element::new("script");
        script
            .children
            .push(property("path", "path", &self.saved_script_path(&resolved)));
        script.children.push(property("string", "name", &name));
        // `Element::new("script")` gives no attributes: Python sets `id` after the properties
        // are written, which puts it first in the tag.
        script.set_attribute("id", &id);
        script
            .children
            .extend(variables.into_iter().map(Node::Element));
        self.scripts_mut().push(Node::Element(script));
        self.sort_scripts();
        self.sync();
        Ok(id)
    }

    /// Python `ScriptManager.remove_script`. Returns the removed script's id (the caller
    /// drops its settings from the script variable registry, GL-155).
    pub fn remove_script(&mut self, path: &str, name: &str) -> Option<String> {
        if self.refuse_edit() {
            return None;
        }
        self.note_edit();
        let at = self.script_index(path, name)?;
        match self.scripts_mut().remove(at) {
            Node::Element(e) => e.attribute("id").map(str::to_owned),
            Node::Text(_) => None,
        }
    }

    /// Python `ScriptManager.rename_script`: a name another script of the file has is
    /// refused silently (as in Python).
    ///
    /// # Errors
    /// No such script.
    pub fn rename_script(&mut self, path: &str, old_name: &str, new_name: &str) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        self.note_edit();
        let wanted = path_key(path);
        let taken = self
            .scripts()
            .iter()
            .any(|s| path_key(&s.path) == wanted && s.name == new_name);
        if taken {
            return Ok(());
        }
        let at = self.script_index(path, old_name).ok_or_else(|| {
            GremlinError::gremlin(format!(
                "Unable to find script {path} with name '{old_name}'"
            ))
        })?;
        if let Node::Element(script) = &mut self.scripts_mut()[at] {
            for node in &mut script.children {
                let Node::Element(p) = node else { continue };
                if p.tag == "property"
                    && p.child("name").and_then(Element::text).as_deref() == Some("name")
                {
                    for inner in &mut p.children {
                        if let Node::Element(value) = inner {
                            if value.tag == "value" {
                                value.set_text(new_name);
                            }
                        }
                    }
                }
            }
        }
        self.sort_scripts();
        self.sync();
        Ok(())
    }

    /// Python `ScriptManager.index_of`.
    ///
    /// # Errors
    /// No such script.
    pub fn script_position(&self, path: &str, name: &str) -> Result<usize> {
        let at = self.script_index(path, name).ok_or_else(|| {
            GremlinError::gremlin(format!("Unable to find script {path} with name '{name}'"))
        })?;
        Ok(self.doc.scripts.children[..at]
            .iter()
            .filter(|n| matches!(n, Node::Element(e) if e.tag == "script"))
            .count())
    }

    /// A script's settings are written again (a value the user changed): its `<variable>`
    /// elements are replaced by `variables`, as `Script.to_xml` writes them.
    ///
    /// # Errors
    /// No such script.
    pub fn set_script_variables(
        &mut self,
        path: &str,
        name: &str,
        variables: Vec<Element>,
    ) -> Result<()> {
        if self.refuse_edit() {
            return Err(Self::refused_error());
        }
        let at = self.script_index(path, name).ok_or_else(|| {
            GremlinError::gremlin(format!("Unable to find script {path} with name '{name}'"))
        })?;
        if let Node::Element(script) = &mut self.scripts_mut()[at] {
            script
                .children
                .retain(|n| !matches!(n, Node::Element(e) if e.tag == "variable"));
            script
                .children
                .extend(variables.into_iter().map(Node::Element));
        }
        self.note_edit();
        self.sync();
        Ok(())
    }
}
