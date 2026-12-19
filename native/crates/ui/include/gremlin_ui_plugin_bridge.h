// SPDX-License-Identifier: GPL-3.0-only
// Factory for PluginBridge (src/plugin_bridge.rs); defined in src/plugin_bridge.cpp.
#pragma once

#include <QtCore/QString>

class PluginBridge;
// A new PluginBridge for the plugin `id`, no parent: the plugin's window takes it.
PluginBridge* gremlin_ui_new_plugin_bridge(const QString& id);
