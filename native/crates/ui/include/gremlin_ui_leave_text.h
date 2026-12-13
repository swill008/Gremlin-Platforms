// SPDX-License-Identifier: GPL-3.0-only
// Leaving a text box (01 S134; was gremlin/ui/leave_text.py LeaveTextFilter); defined in
// src/leave_text.cpp, also compiled by the Qt Quick Test runner (test/qml/runner).
#pragma once

#include <cstdint>

// Installs the application-wide filter on the application at `app` (0: the running one) (owned by it, as
// Python's was); its QObject address. Esc or a press outside the text box being typed in
// leaves it, keeping what was typed; see src/leave_text.cpp for the exact rules.
uint64_t gremlin_ui_leave_text_install(uint64_t app);
