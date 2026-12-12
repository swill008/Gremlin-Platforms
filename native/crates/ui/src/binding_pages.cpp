// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the binding pages' objects (src/binding_catalog.rs,
// src/control_layout_model.rs).
#include "gremlin_ui_binding_pages.h"
#include "gremlin_ui/src/binding_catalog.cxxqt.h"
#include "gremlin_ui/src/control_layout_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QPointer>

#include <algorithm>
#include <mutex>
#include <vector>

namespace {
std::mutex g_live_lock;

std::vector<QPointer<QObject>>& live_models()
{
    static std::vector<QPointer<QObject>> list;
    return list;
}
} // namespace

void gremlin_ui_layout_register(const ControlLayoutModel& model)
{
    std::lock_guard<std::mutex> hold(g_live_lock);
    auto& list = live_models();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& p) { return p.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(const_cast<ControlLayoutModel*>(&model)));
}

void gremlin_ui_osc_layout_register(const ControlLayoutModel& model)
{
    gremlin_ui_layout_register(model);
}

void gremlin_ui_layout_deliver(const QString& what, const QString& first, const QString& second)
{
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_live_lock);
        auto& list = live_models();
        list.erase(std::remove_if(list.begin(), list.end(),
                                  [](const QPointer<QObject>& p) { return p.isNull(); }),
                   list.end());
        copy = list;
    }
    for (const auto& entry : copy) {
        // A handler for an earlier model may have deleted this one: the QPointer says so.
        QObject* object = entry.data();
        if (object == nullptr) {
            continue;
        }
        QMetaObject::invokeMethod(object, "_onNotice", Qt::AutoConnection, Q_ARG(QString, what),
                                  Q_ARG(QString, first), Q_ARG(QString, second));
    }
}

// The connection Python's EditLock made at construction:
// Backend.instance.activityChanged -> lockedChanged (direct, so QML hears Run and Stop at once).
bool gremlin_ui_edit_lock_follow(EditLock& lock, std::size_t owner)
{
    auto* sender = reinterpret_cast<QObject*>(owner);
    return static_cast<bool>(
        QObject::connect(sender, SIGNAL(activityChanged()), &lock, SIGNAL(lockedChanged())));
}

ControlLayoutModel* gremlin_ui_new_control_layout_model()
{
    return new ControlLayoutModel();
}

bool gremlin_ui_layout_emit(ControlLayoutModel& model, const QString& name)
{
    const QByteArray method = name.toUtf8();
    return QMetaObject::invokeMethod(&model, method.constData(), Qt::DirectConnection);
}

QObject* gremlin_ui_layout_pane(std::size_t address)
{
    return reinterpret_cast<QObject*>(address);
}
