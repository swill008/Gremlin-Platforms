// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the binding pages' objects (src/binding_catalog.rs,
// src/control_layout_model.rs).
#include "gremlin_ui_binding_pages.h"
#include "gremlin_ui/src/binding_catalog.cxxqt.h"
#include "gremlin_ui/src/control_layout_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QObject>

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

bool gremlin_ui_layout_emit_text(ControlLayoutModel& model, const QString& name,
                                 const QString& text)
{
    const QByteArray method = name.toUtf8();
    return QMetaObject::invokeMethod(&model, method.constData(), Qt::DirectConnection,
                                     Q_ARG(QString, text));
}

QObject* gremlin_ui_layout_pane(std::size_t address)
{
    return reinterpret_cast<QObject*>(address);
}
