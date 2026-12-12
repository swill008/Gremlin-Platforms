// SPDX-License-Identifier: GPL-3.0-only
// Factory and direct delivery for DeviceListModel (src/device_list_model.rs).
#include "gremlin_ui_device_models.h"
#include "gremlin_ui/src/device_list_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QPointer>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
std::mutex g_lock;

std::vector<QPointer<QObject>>& live()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}
} // namespace

DeviceListModel* gremlin_ui_new_device_list_model(std::size_t parent)
{
    auto* model = new DeviceListModel();
    if (parent != 0) {
        model->setParent(reinterpret_cast<QObject*>(parent));
    }
    return model;
}

void gremlin_ui_device_list_register(const DeviceListModel& model)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = live();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& e) { return e.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(const_cast<DeviceListModel*>(&model)));
}

void gremlin_ui_device_list_deliver(int kind)
{
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        copy = live();
    }
    const char* slot = kind == 0 ? "deviceChangeEvent" : kind == 1 ? "profileChanged" : "namesChanged";
    for (const auto& entry : copy) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, slot, Qt::AutoConnection);
        }
    }
}
