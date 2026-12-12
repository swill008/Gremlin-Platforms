// SPDX-License-Identifier: GPL-3.0-only
// Helper for the Sensitivity window's object (src/sensitivity_model.rs); defined in
// src/sensitivity_live.cpp.
#pragma once

#include <QtCore/QObject>
#include <cstddef>

// The QObject* at `address` (0: none).
QObject* gremlin_ui_sensitivity_object(std::size_t address);
