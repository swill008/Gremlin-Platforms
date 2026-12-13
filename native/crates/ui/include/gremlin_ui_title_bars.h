// SPDX-License-Identifier: GPL-3.0-only
// Title bars (01 S57; was gremlin/ui/window_titles.py TitleBars): defined in
// src/title_bars.cpp, reached from Rust through src/title_bars.rs. Main (Qt) thread only.
#pragma once

#include <cstdint>

#include <QtCore/QString>

// A new TitleBars owned by the application `app` (0: the running application; a QObject child, as Python's was). With
// `watch_shown` it is the application's event filter: every QWindow shown is watched. With
// `native` the bar's text is written with SetWindowTextW (Windows only); without, it is only
// kept (title_bars_last), which is what tests use. Returns its QObject address.
uint64_t gremlin_ui_title_bars_new(uint64_t app, const QString& program, bool native,
                                   bool watch_shown);
// Watches `window` (a QWindow address) and writes its bar now.
void gremlin_ui_title_bars_watch(uint64_t bars, uint64_t window);
// The last text written ("" before any).
QString gremlin_ui_title_bars_last(uint64_t bars);

