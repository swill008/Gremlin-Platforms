// SPDX-License-Identifier: GPL-3.0-only
// Factory, identifier makers and direct delivery for Device (src/device_model.rs); defined in
// src/device_model.cpp.
#pragma once

#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <cstddef>

class Device;

// A new Device owned by the QObject at `parent` (0: none).
Device* gremlin_ui_new_device(std::size_t parent);

// Lists a Device so Python's signals reach it now.
void gremlin_ui_device_register(const Device& device);

// Calls the slot for `kind` (0 device change event, 1 profile changed, 2 input item changed with
// `index`) on every listed Device, as the Python connections did (queued from another thread).
void gremlin_ui_device_deliver(int kind, int index);

// A new InputIdentifier owned by `parent`, its `fields` set (silently: nobody listens yet).
QVariant gremlin_ui_new_identifier_for(const Device& parent, const QStringList& fields);

// `inputIdentifier(index)` of the Device at `address`: the identifier's address (0 when it raised).
std::size_t gremlin_ui_device_identifier(std::size_t address, int index);
