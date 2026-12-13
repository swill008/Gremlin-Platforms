// SPDX-License-Identifier: GPL-3.0-only
// Factory and direct delivery for ControlPicker (src/control_picker_model.rs).
#include "gremlin_ui_control_picker.h"
#include "gremlin_ui/src/control_picker_model.cxxqt.h"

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

std::size_t gremlin_ui_new_control_picker(std::size_t parent, std::uint64_t handle)
{
    if (parent == 0) {
        return 0;
    }
    auto* owner = reinterpret_cast<QObject*>(parent);
    const QString name = QStringLiteral("picker");
    if (auto* found = owner->findChild<ControlPicker*>(name, Qt::FindDirectChildrenOnly)) {
        return reinterpret_cast<std::size_t>(static_cast<QObject*>(found));
    }
    auto* picker = new ControlPicker();
    picker->setObjectName(name);
    picker->setParent(owner);
    picker->setHandle(handle);
    {
        std::lock_guard<std::mutex> hold(g_lock);
        auto& list = live();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const QPointer<QObject>& e) { return e.isNull(); }),
                   list.end());
        list.push_back(QPointer<QObject>(picker));
    }
    return reinterpret_cast<std::size_t>(static_cast<QObject*>(picker));
}

void gremlin_ui_control_pickers_changed()
{
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        copy = live();
    }
    for (const auto& entry : copy) {
        // A handler for an earlier picker may have deleted this one: the QPointer says so.
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, "changed", Qt::DirectConnection);
        }
    }
}
