// SPDX-License-Identifier: GPL-3.0-only
// Delivery to the Xbox page's models (src/xbox_device_model.rs), the way Python's signal
// connections did: Qt's own connection types decide between a direct call and a queued one.
#include "gremlin_ui_xbox.h"
#include "gremlin_ui_seen.h"
#include "gremlin_ui/src/xbox_device_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QPointer>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
using List = std::vector<QPointer<QObject>>;

std::mutex g_lock;

List& lists() { static List l; return l; }
List& sections() { static List l; return l; }
List& chips() { static List l; return l; }

// A model the live values reach, with what is known of its window (01 S207).
struct LiveEntry {
    QPointer<QObject> object;
    std::shared_ptr<GremlinSight> sight;
};
using LiveList = std::vector<LiveEntry>;

LiveList& lives() { static LiveList l; return l; }

void add(List& list, QObject* object)
{
    std::lock_guard<std::mutex> hold(g_lock);
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& p) { return p.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(object));
}

List copy(const List& list)
{
    std::lock_guard<std::mutex> hold(g_lock);
    return list;
}
} // namespace

void gremlin_ui_xbox_register_list(const XboxOutputListModel& model)
{
    add(lists(), const_cast<XboxOutputListModel*>(&model));
}

void gremlin_ui_xbox_register_sections(const XboxPadSectionsModel& model)
{
    add(sections(), const_cast<XboxPadSectionsModel*>(&model));
}

void gremlin_ui_xbox_register_chips(const XboxPadChipsModel& model)
{
    add(chips(), const_cast<XboxPadChipsModel*>(&model));
}

void gremlin_ui_xbox_register_live(const XboxPadLive& model)
{
    QObject* object = const_cast<XboxPadLive*>(&model);
    auto sight = gremlin_ui_sight_watch(object);
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = lives();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const LiveEntry& e) { return e.object.isNull(); }),
               list.end());
    list.push_back({QPointer<QObject>(object), std::move(sight)});
}

void gremlin_ui_xbox_notice(int32_t notice)
{
    // The list takes bindings, names and logical; the sections take all four; the chips
    // take bindings and names.
    if (notice != 3) {
        for (const auto& p : copy(lists())) {
            if (QObject* o = p.data()) {
                QMetaObject::invokeMethod(o, "_reloadSoon", Qt::AutoConnection);
            }
        }
    }
    for (const auto& p : copy(sections())) {
        if (QObject* o = p.data()) {
            QMetaObject::invokeMethod(o, "_reloadSoon", Qt::AutoConnection);
        }
    }
    if (notice == 0 || notice == 1) {
        for (const auto& p : copy(chips())) {
            if (QObject* o = p.data()) {
                QMetaObject::invokeMethod(o, "reload", Qt::AutoConnection);
            }
        }
    }
}

void gremlin_ui_xbox_event(const QString& guid, const QString& identifier,
                           const QString& kind, double value, bool has_value, bool pressed,
                           bool queued)
{
    const auto type = queued ? Qt::QueuedConnection : Qt::AutoConnection;
    LiveList found;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        found = lives();
    }
    const auto key = [&]() {
        return guid + QLatin1Char('/') + kind + QLatin1Char('/') + identifier;
    };
    for (const auto& e : found) {
        gremlin_ui_sight_send(*e.sight, key, [=, object = e.object]() {
            if (QObject* o = object.data()) {
                QMetaObject::invokeMethod(o, "_onEvent", type, Q_ARG(QString, guid),
                                          Q_ARG(QString, identifier), Q_ARG(QString, kind),
                                          Q_ARG(double, value), Q_ARG(bool, has_value),
                                          Q_ARG(bool, pressed));
            }
        });
    }
}

bool gremlin_ui_xbox_live_seen(const XboxPadLive& model)
{
    return gremlin_ui_sight_of(&model);
}
