// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery to the mapped-control models (src/mapped_model.rs).
#include "gremlin_ui_device_map.h"
#include "gremlin_ui/src/mapped_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QPointer>
#include <QtCore/QThread>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
struct Entry {
    QPointer<QObject> object;
    uint64_t id;
};

std::mutex g_lock;

std::vector<Entry>& live()
{
    static std::vector<Entry> list;
    return list;
}

void add(QObject* object, uint64_t id)
{
    std::lock_guard<std::mutex> hold(g_lock);
    live().push_back({QPointer<QObject>(object), id});
}
} // namespace

void gremlin_ui_mapped_register_axis(const MappedAxisModel& model, uint64_t id)
{
    add(const_cast<MappedAxisModel*>(&model), id);
}

void gremlin_ui_mapped_register_button(const MappedButtonModel& model, uint64_t id)
{
    add(const_cast<MappedButtonModel*>(&model), id);
}

void gremlin_ui_mapped_register_hat(const MappedHatModel& model, uint64_t id)
{
    add(const_cast<MappedHatModel*>(&model), id);
}

bool gremlin_ui_mapped_deliver(uint64_t skip)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr || QThread::currentThread() != app->thread()) {
        return false;
    }
    std::vector<Entry> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        auto& list = live();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const Entry& e) { return e.object.isNull(); }),
                   list.end());
        copy = list;
    }
    for (const auto& entry : copy) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.object.data();
        if (object == nullptr || entry.id == skip) {
            continue;
        }
        QMetaObject::invokeMethod(object, "_reload", Qt::DirectConnection);
    }
    return true;
}
