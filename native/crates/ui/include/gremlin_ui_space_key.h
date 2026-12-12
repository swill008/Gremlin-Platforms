// SPDX-License-Identifier: GPL-3.0-only
// The application-wide key filter of `DeviceMapSpaceKey` (src/space_key_model.rs); defined in
// src/space_key.cpp.
#pragma once

class DeviceMapSpaceKey;

// Installs the filter on the application, owned by `model` (deleted with it, which removes it),
// as Python installed the model itself. It hands every key press and release, and the
// application losing focus, to the model's `_onEvent` at once; it never accepts an event.
void gremlin_ui_space_key_install(DeviceMapSpaceKey& model);
