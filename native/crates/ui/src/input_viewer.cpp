// SPDX-License-Identifier: GPL-3.0-only
// Delivery to the vJoy Viewer's models (src/input_viewer_model.rs), the way Python's signal
// connections did: Qt's own connection types decide between a direct call and a queued one.
#include "gremlin_ui_input_viewer.h"
#include "gremlin_ui_seen.h"
#include "gremlin_ui/src/input_viewer_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QPointer>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
using List = std::vector<QPointer<QObject>>;

std::mutex g_lock;

List& devices() { static List l; return l; }
List& axes() { static List l; return l; }
List& buttons() { static List l; return l; }
List& editors() { static List l; return l; }
List& claimeds() { static List l; return l; }

// A model the live values reach, with what is known of its window (01 S207).
struct LiveEntry {
    QPointer<QObject> object;
    std::shared_ptr<GremlinSight> sight;
};
using LiveList = std::vector<LiveEntry>;

LiveList& lives() { static LiveList l; return l; }
LiveList& states() { static LiveList l; return l; }

void add(LiveList& list, QObject* object)
{
    auto sight = gremlin_ui_sight_watch(object);
    std::lock_guard<std::mutex> hold(g_lock);
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const LiveEntry& e) { return e.object.isNull(); }),
               list.end());
    list.push_back({QPointer<QObject>(object), std::move(sight)});
}

LiveList copy(const LiveList& list)
{
    std::lock_guard<std::mutex> hold(g_lock);
    return list;
}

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

void call(const List& list, const char* slot)
{
    for (const auto& p : copy(list)) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        if (QObject* o = p.data()) {
            QMetaObject::invokeMethod(o, slot, Qt::AutoConnection);
        }
    }
}

void call(const LiveList& list, const char* slot)
{
    for (const auto& e : copy(list)) {
        if (QObject* o = e.object.data()) {
            QMetaObject::invokeMethod(o, slot, Qt::AutoConnection);
        }
    }
}

QString control_key(const QString& device, const QString& kind, const QString& identifier)
{
    return device + QLatin1Char('/') + kind + QLatin1Char('/') + identifier;
}
} // namespace

bool gremlin_ui_viewer_live_seen(const PairLiveThrottle& model)
{
    return gremlin_ui_sight_of(&model);
}

bool gremlin_ui_viewer_state_seen(const DeviceLiveState& model)
{
    return gremlin_ui_sight_of(&model);
}

void gremlin_ui_viewer_register_devices(const ModulePairDeviceModel& model)
{
    add(devices(), const_cast<ModulePairDeviceModel*>(&model));
}

void gremlin_ui_viewer_register_axes(const ModulePairAxisModel& model)
{
    add(axes(), const_cast<ModulePairAxisModel*>(&model));
}

void gremlin_ui_viewer_register_buttons(const ModulePairButtonModel& model)
{
    add(buttons(), const_cast<ModulePairButtonModel*>(&model));
}

void gremlin_ui_viewer_register_live(const PairLiveThrottle& model)
{
    add(lives(), const_cast<PairLiveThrottle*>(&model));
}

void gremlin_ui_viewer_register_editor_devices(const ViewerDeviceModel& model)
{
    add(editors(), const_cast<ViewerDeviceModel*>(&model));
}

void gremlin_ui_viewer_register_claimed(const ModuleClaimedInputModel& model)
{
    add(claimeds(), const_cast<ModuleClaimedInputModel*>(&model));
}

void gremlin_ui_viewer_register_state(const DeviceLiveState& model)
{
    add(states(), const_cast<DeviceLiveState*>(&model));
}

void gremlin_ui_viewer_notice(int32_t notice)
{
    switch (notice) {
    case 5: // profileChanged
        call(claimeds(), "reload");
        break;
    case 6: // inputItemChanged
        for (const auto& p : copy(claimeds())) {
            if (QObject* o = p.data()) {
                QMetaObject::invokeMethod(o, "_refreshOne", Qt::AutoConnection, Q_ARG(int, 0));
            }
        }
        break;
    case 0: // bindingsChanged
        call(editors(), "reload");
        call(devices(), "reload");
        call(axes(), "_reloadSoon");
        call(buttons(), "_reloadSoon");
        call(lives(), "_refreshVjoyIds");
        break;
    case 1: // configChanged
        call(claimeds(), "reload");
        call(devices(), "reload");
        call(axes(), "_reload");
        call(buttons(), "_reload");
        break;
    case 2: // deviceNamesChanged
        call(editors(), "reload");
        call(devices(), "reload");
        break;
    case 3: // device_change_event
        call(editors(), "reload");
        call(devices(), "reload");
        call(claimeds(), "_deviceListChanged");
        call(states(), "_deviceListChanged");
        break;
    default:
        break;
    }
}

void gremlin_ui_viewer_event(const QString& device_key, const QString& kind,
                             const QString& identifier, double value, bool has_value,
                             int32_t pressed, const QString& hat, double hat_a, double hat_b,
                             bool queued)
{
    const auto type = queued ? Qt::QueuedConnection : Qt::AutoConnection;
    const auto key = [&]() { return control_key(device_key, kind, identifier); };
    for (const auto& e : copy(lives())) {
        gremlin_ui_sight_send(*e.sight, key, [=, object = e.object]() {
            if (QObject* o = object.data()) {
                QMetaObject::invokeMethod(
                    o, "_onEvent", type, Q_ARG(QString, device_key), Q_ARG(QString, kind),
                    Q_ARG(QString, identifier), Q_ARG(double, value), Q_ARG(bool, has_value),
                    Q_ARG(int, pressed), Q_ARG(QString, hat), Q_ARG(double, hat_a),
                    Q_ARG(double, hat_b));
            }
        });
    }
}

void gremlin_ui_viewer_live_event(const QString& device_key, const QString& device_uuid,
                                  const QString& kind, const QString& identifier,
                                  const QString& number_kind, double number,
                                  const QString& number_error, double value, bool has_value,
                                  bool pressed, int32_t hat_x, int32_t hat_y, bool queued)
{
    const auto type = queued ? Qt::QueuedConnection : Qt::AutoConnection;
    const auto key = [&]() { return control_key(device_key, kind, identifier); };
    for (const auto& e : copy(states())) {
        gremlin_ui_sight_send(*e.sight, key, [=, object = e.object]() {
            if (QObject* o = object.data()) {
                QMetaObject::invokeMethod(
                    o, "_onEvent", type, Q_ARG(QString, device_key),
                    Q_ARG(QString, device_uuid), Q_ARG(QString, kind),
                    Q_ARG(QString, identifier), Q_ARG(QString, number_kind),
                    Q_ARG(double, number), Q_ARG(QString, number_error), Q_ARG(double, value),
                    Q_ARG(bool, has_value), Q_ARG(bool, pressed), Q_ARG(int, hat_x),
                    Q_ARG(int, hat_y));
            }
        });
    }
}

void gremlin_ui_viewer_run(bool queued)
{
    const auto type = queued ? Qt::QueuedConnection : Qt::AutoConnection;
    for (const auto& e : copy(states())) {
        if (QObject* o = e.object.data()) {
            QMetaObject::invokeMethod(o, "_notifyLocked", type);
        }
    }
}
