// SPDX-License-Identifier: GPL-3.0-only
// C++ helpers for Qt calls cxx-qt-lib does not bind (see src/lib.rs).
#include "gremlin_ui_shim.h"

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <windows.h>

namespace gremlin_ui_shim {

// QT_VERSION_STR of the Qt headers this shim was compiled against.
rust::String qt_build_version()
{
    return rust::String(QT_VERSION_STR);
}

rust::String qt_version()
{
    return rust::String(qVersion());
}

// The module that holds qVersion, i.e. the Qt6Core.dll this code was bound to.
rust::String qtcore_path()
{
    HMODULE mod = nullptr;
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                            reinterpret_cast<LPCWSTR>(&qVersion), &mod))
        return rust::String();
    wchar_t path[32768] = {0};
    DWORD n = GetModuleFileNameW(mod, path, 32768);
    return rust::String(QString::fromWCharArray(path, static_cast<int>(n)).toStdString());
}

bool set_context_property(std::size_t engine, rust::Str name, std::size_t object)
{
    auto* e = qobject_cast<QQmlEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr)
        return false;
    e->rootContext()->setContextProperty(
        QString::fromUtf8(name.data(), static_cast<qsizetype>(name.size())),
        reinterpret_cast<QObject*>(object));
    return true;
}

}
