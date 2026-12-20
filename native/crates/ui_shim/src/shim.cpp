// SPDX-License-Identifier: GPL-3.0-only
// C++ helpers for Qt calls cxx-qt-lib does not bind (see src/lib.rs).
#include "gremlin_root_context.h"
#include "gremlin_ui_shim.h"

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>

namespace gremlin_ui_shim {

rust::String qt_version()
{
    return rust::String(qVersion());
}

bool set_context_property(std::size_t engine, rust::Str name, std::size_t object)
{
    auto* e = qobject_cast<QQmlEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr)
        return false;
    gremlin_root_context::set_root_property(
        e, QString::fromUtf8(name.data(), static_cast<qsizetype>(name.size())),
        reinterpret_cast<QObject*>(object));
    return true;
}

}
