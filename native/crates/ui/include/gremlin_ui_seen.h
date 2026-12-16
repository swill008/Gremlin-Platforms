// SPDX-License-Identifier: GPL-3.0-only
// Live values go only to a window that can be seen (01 S207): one owner of "is it shown?",
// used by every model the input module feed reaches; defined in src/seen.cpp.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QString>

#include <atomic>
#include <functional>
#include <map>
#include <memory>
#include <mutex>

// One model's window: shown, or hidden, minimized or in the tray.
struct GremlinSight {
    std::atomic<bool> seen{true};
    std::mutex lock;
    // The newest value of each control that came while hidden, sent when it is shown again.
    std::map<QString, std::function<void()>> held;
};

// Follows the window `object` is in (its nearest item's or window's). A model in no window
// counts as seen. When the window is shown again the held values go out and then the model's
// `_seenAgain` slot runs, if it has one.
std::shared_ptr<GremlinSight> gremlin_ui_sight_watch(QObject* object);

// Sends a live value (`send` posts it to the model's thread), or holds it under `key`, in
// place of an older one, while the window can't be seen. Any thread.
void gremlin_ui_sight_send(GremlinSight& sight, const std::function<QString()>& key,
                           const std::function<void()>& send);

// The model's window can be seen (true for a model nobody watches). Any thread.
bool gremlin_ui_sight_of(const QObject* object);

// Tests: "" when live values stop and come back with a window as they should.
QString gremlin_ui_sight_check();
