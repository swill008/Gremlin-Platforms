// SPDX-License-Identifier: GPL-3.0-only
// The screens and windows `WindowPlacement` (src/window_placement_model.rs) places; defined in
// src/placement.cpp. Windows are passed by the address of their QObject; every call checks it
// is a QWindow first (`gremlin_ui_place_window_ok`). All calls are on the Qt thread.
#pragma once

#include <cstddef>
#include <cstdint>

// The screens, in `QGuiApplication::screens()` order.
int32_t gremlin_ui_place_screen_count();
// field 0..3: availableGeometry x, y, width, height; 4: devicePixelRatio.
double gremlin_ui_place_screen_field(int32_t index, int32_t field);
// The index of the screen under the mouse, else the primary one; -1 when there is none.
int32_t gremlin_ui_place_cursor_screen();
// The index of the given window's screen, else the mouse's (`_main_window_screen`); -1 when none.
int32_t gremlin_ui_place_main_screen(std::size_t window);

bool gremlin_ui_place_window_ok(std::size_t window);
// field 0, 1: minimumSize width, height; 2..5: frameMargins left, top, right, bottom;
// 6: isVisible; 7: visibility() == Maximized; 8..11: x, y, width, height.
int64_t gremlin_ui_place_window_get(std::size_t window, int32_t field);
double gremlin_ui_place_window_dpr(std::size_t window);
// op 0: setVisibility(a ? Maximized : Windowed); 1: setWindowStates(a ? WindowMaximized :
// WindowNoState); 2: setGeometry(a, b, c, d); 3, 4: setMinimumWidth, setMinimumHeight(a);
// 5, 6: setWidth, setHeight(a); 7: show minimized, kept maximized for the restore when it was
// placed so; 8: show (setVisible) in the state it was placed in.
void gremlin_ui_place_window_set(std::size_t window, int32_t op, int64_t a, int64_t b,
                                 int64_t c, int64_t d);
