// SPDX-License-Identifier: GPL-3.0-only
// Factory for PluginBridge (src/plugin_bridge.rs): 15 S8, a plugin window's `plugin`.
#include "gremlin_ui_plugin_bridge.h"
#include "gremlin_ui/src/plugin_bridge.cxxqt.h"

PluginBridge* gremlin_ui_new_plugin_bridge(const QString& id)
{
    auto* bridge = new PluginBridge();
    bridge->setPluginIdTo(id);
    return bridge;
}
