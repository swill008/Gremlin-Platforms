// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the binding pages' objects (src/binding_catalog.rs).
#include "gremlin_ui_binding_pages.h"
#include "gremlin_ui/src/binding_catalog.cxxqt.h"

#include <QtCore/QObject>

// The connection Python's EditLock made at construction:
// Backend.instance.activityChanged -> lockedChanged (direct, so QML hears Run and Stop at once).
bool gremlin_ui_edit_lock_follow(EditLock& lock, std::size_t owner)
{
    auto* sender = reinterpret_cast<QObject*>(owner);
    return static_cast<bool>(
        QObject::connect(sender, SIGNAL(activityChanged()), &lock, SIGNAL(lockedChanged())));
}
