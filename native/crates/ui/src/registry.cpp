// SPDX-License-Identifier: GPL-3.0-only
// Live objects by class number, and direct delivery of Python's signals to them.
#include "gremlin_ui_registry.h"

#include <QtCore/QMetaObject>
#include <QtCore/QPointer>

#include <algorithm>
#include <map>
#include <mutex>
#include <vector>

namespace {
std::mutex g_lock;

std::map<int, std::vector<QPointer<QObject>>>& live()
{
    static std::map<int, std::vector<QPointer<QObject>>> map;
    return map;
}

std::vector<QPointer<QObject>> copy_of(int cls)
{
    std::lock_guard<std::mutex> hold(g_lock);
    return live()[cls];
}
} // namespace

void gremlin_ui_registry_add(int cls, const QObject& object)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = live()[cls];
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& e) { return e.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(const_cast<QObject*>(&object)));
}

void gremlin_ui_registry_deliver(int cls, int slot)
{
    const char* name = slot == 0 ? "refreshModel" : "refreshSeries";
    for (const auto& entry : copy_of(cls)) {
        // A handler for an earlier object may have deleted this one: the QPointer says so.
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, name, Qt::AutoConnection);
        }
    }
}

void gremlin_ui_registry_axis_event(int cls, const QString& guid, int type, int identifier,
                                    double value, bool synthetic)
{
    for (const auto& entry : copy_of(cls)) {
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, "onJoystickEvent", Qt::AutoConnection,
                                      Q_ARG(QString, guid), Q_ARG(int, type),
                                      Q_ARG(int, identifier), Q_ARG(double, value),
                                      Q_ARG(bool, synthetic));
        }
    }
}
