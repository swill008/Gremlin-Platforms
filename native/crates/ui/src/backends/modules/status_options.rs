// SPDX-License-Identifier: GPL-3.0-only

//! The options the page keeps under `display` / `status`.

use gremlin_core::config::{PropertyType, Value as CfgValue};

/// The options the page keeps under `display` / `status` (`module_model._ensure_display_
/// options`): (name, type, initial, description, exposed, properties).
#[derive(Clone, Debug)]
pub struct StatusOption {
    pub name: &'static str,
    pub data_type: PropertyType,
    pub initial: CfgValue,
    pub description: &'static str,
    pub expose: bool,
    pub properties: &'static [(&'static str, f64)],
}

/// `module_model._ensure_display_options`' nine options, in its order.
pub fn status_options() -> Vec<StatusOption> {
    let text = |name, description| StatusOption {
        name,
        data_type: PropertyType::String,
        initial: CfgValue::Text(String::new()),
        description,
        expose: false,
        properties: &[],
    };
    vec![
        text(
            "hidden-slugs",
            "Ignored Status card slugs (comma separated).",
        ),
        StatusOption {
            name: "show-stubs",
            data_type: PropertyType::Bool,
            initial: CfgValue::Bool(true),
            description: "Show a card for each device without a module.",
            expose: true,
            properties: &[],
        },
        text("card-order", "Status card order (comma separated slugs)."),
        StatusOption {
            name: "compact-view",
            data_type: PropertyType::Bool,
            initial: CfgValue::Bool(false),
            description: "Status compact cards: text only, no device image.",
            expose: true,
            properties: &[],
        },
        StatusOption {
            name: "show-disconnected",
            data_type: PropertyType::Bool,
            initial: CfgValue::Bool(true),
            description: "Show a card for each device seen before that isn't plugged in.",
            expose: true,
            properties: &[],
        },
        StatusOption {
            name: "split-mode",
            data_type: PropertyType::String,
            initial: CfgValue::Text("none".into()),
            description: "Status split: none, vertical, or horizontal.",
            expose: false,
            properties: &[],
        },
        StatusOption {
            name: "split-ratio",
            data_type: PropertyType::Float,
            initial: CfgValue::Float(0.5),
            description: "Status splitter position (0.2\u{2013}0.8).",
            expose: false,
            properties: &[("min", 0.2), ("max", 0.8)],
        },
        text("card-stacks", "Status card stacks (slug+slug|slug)."),
        text("card-sizes", "Status card sizes (slug=WxH)."),
        text(
            "kept-stubs",
            "Devices kept visible as stubs after Delete Device.",
        ),
    ]
}
