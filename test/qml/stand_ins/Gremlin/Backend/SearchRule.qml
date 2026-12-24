// SPDX-License-Identifier: GPL-3.0-only

// Test stand-in for the Rust SearchRule (native/crates/ui search_rule_model.rs): the plain
// typed-text part of the rule (no tags: the query is all typed text, found in any case).
import QtQml

QtObject {
    function finds(query, text) {
        var typed = String(query).trim().toLowerCase()
        return typed === "" || String(text).toLowerCase().indexOf(typed) >= 0
    }
    function tags(query) { return [] }
    function typed(query) { return String(query) }
    function spans(tag, text) { return [] }
}
