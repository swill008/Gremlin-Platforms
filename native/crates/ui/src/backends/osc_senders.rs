// SPDX-License-Identifier: GPL-3.0-only

//! `gremlin/ui/osc_option.add_sender`: adds an address or range to the server's Allowed
//! senders in OSC's file. One owner for the Monitor's "Allow this sender" and (wave 3) the
//! Server section's list.

use gremlin_core::osc_files::{sender_entry, OscResult};
use gremlin_core::owners::OscFilesOwner;
use serde_json::Value;

/// `osc_option.SENDER_HINT`.
pub const SENDER_HINT: &str = "Type an IP address (192.168.1.5) or a range (192.168.1.0/24).";

/// `add_sender(text)`: (true, "") when added, (true, "<entry> is already in the list.")
/// when it was there, (false, why) when refused; Err when the file can't be written.
pub fn add_sender(files: &dyn OscFilesOwner, text: &str) -> OscResult<(bool, String)> {
    let Some(entry) = sender_entry(text) else {
        return Ok((false, SENDER_HINT.to_owned()));
    };
    let mut server = files.read_server()?;
    let mut senders: Vec<Value> = match server.get("allow_senders") {
        Some(Value::Array(list)) => list.clone(),
        _ => Vec::new(),
    };
    if senders.iter().any(|s| s.as_str() == Some(entry.as_str())) {
        return Ok((true, format!("{entry} is already in the list.")));
    }
    senders.push(Value::String(entry));
    server.insert("allow_senders".to_owned(), Value::Array(senders));
    files.write_server(&server, "OSC Module Setup")?;
    Ok((true, String::new()))
}

// J2-W3A: the Server section's remove, next to its add.

/// `remove_sender(entry)`: removes one allow-list entry; `Ok(false)` when it isn't there.
pub fn remove_sender(files: &dyn OscFilesOwner, entry: &str) -> OscResult<bool> {
    let mut server = files.read_server()?;
    let senders: Vec<Value> = match server.get("allow_senders") {
        Some(Value::Array(list)) => list.clone(),
        _ => Vec::new(),
    };
    // `sender_entry(entry) or str(entry or "").strip()`
    let wanted =
        sender_entry(entry).unwrap_or_else(|| gremlin_core::pytext::strip(entry).to_owned());
    if !senders.iter().any(|s| s.as_str() == Some(wanted.as_str())) {
        return Ok(false);
    }
    server.insert(
        "allow_senders".to_owned(),
        Value::Array(
            senders
                .into_iter()
                .filter(|s| s.as_str() != Some(wanted.as_str()))
                .collect(),
        ),
    );
    files.write_server(&server, "OSC Module Setup")?;
    Ok(true)
}
