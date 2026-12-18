// SPDX-License-Identifier: GPL-3.0-only

//! What a device file would do on this PC, for the question before an import, a copy or a
//! restore (08 S137, S139; 10 S69).

use serde_json::{json, Value};

/// A program or profile of the file that does nothing until it is linked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkFact {
    /// "program" or "profile".
    pub kind: String,
    /// The path as it came (`file_refs::shown`): the key of `Selection::links`.
    pub path: String,
    pub arguments: String,
    /// Where it is used: "Button 20 in Keys".
    pub inputs: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub links: Vec<LinkFact>,
    /// Whole sentences: keys it types, addresses it sends to, sounds it brings, controls the
    /// vJoy here doesn't have.
    pub does: Vec<String>,
}

impl Facts {
    /// `{"links": [{kind, path, arguments, inputs}], "does": [text]}`.
    pub fn to_value(&self) -> Value {
        let links: Vec<Value> = self
            .links
            .iter()
            .map(|l| json!({"kind": l.kind, "path": l.path, "arguments": l.arguments, "inputs": l.inputs}))
            .collect();
        json!({"links": links, "does": self.does})
    }
}
