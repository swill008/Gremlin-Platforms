// SPDX-License-Identifier: GPL-3.0-only
// Factory, identifier makers and direct delivery for Device (src/device_model.rs).
#include "gremlin_ui_device.h"
#include "gremlin_ui_identifier.h"
#include "gremlin_ui/src/device_model.cxxqt.h"
#include "gremlin_ui/src/input_identifier_model.cxxqt.h"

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

Device* gremlin_ui_new_device(std::size_t parent)
{
    auto* device = new Device();
    if (parent != 0) {
        device->setParent(reinterpret_cast<QObject*>(parent));
    }
    return device;
}

void gremlin_ui_device_register(const Device& device)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = live();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& e) { return e.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(const_cast<Device*>(&device)));
}

void gremlin_ui_device_deliver(int kind, int index)
{
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        copy = live();
    }
    for (const auto& entry : copy) {
        QObject* object = entry.data();
        if (object == nullptr) {
            continue;
        }
        if (kind == 0) {
            QMetaObject::invokeMethod(object, "deviceChangeEvent", Qt::AutoConnection);
        } else if (kind == 1) {
            QMetaObject::invokeMethod(object, "profileChanged", Qt::AutoConnection);
        } else {
            QMetaObject::invokeMethod(object, "inputItemChanged", Qt::AutoConnection,
                                      Q_ARG(int, index));
        }
    }
}

QVariant gremlin_ui_new_identifier_for(const Device& parent, const QStringList& fields)
{
    auto* identifier = new InputIdentifier();
    identifier->setParent(const_cast<Device*>(&parent));
    identifier->setProperty("fields", fields);
    return QVariant::fromValue(static_cast<QObject*>(identifier));
}

std::size_t gremlin_ui_device_identifier(std::size_t address, int index)
{
    auto* object = reinterpret_cast<QObject*>(address);
    QVariant out;
    if (object == nullptr
        || !QMetaObject::invokeMethod(object, "inputIdentifier", Qt::DirectConnection,
                                      Q_RETURN_ARG(QVariant, out), Q_ARG(int, index))) {
        return 0;
    }
    return reinterpret_cast<std::size_t>(out.value<QObject*>());
}
