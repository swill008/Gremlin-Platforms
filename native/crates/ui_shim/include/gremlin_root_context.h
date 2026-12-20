// The root QML context's properties, listed as they are set (audit Q17).
//
// A QQmlContext can't say which properties it holds, and a plugin's window (program plugins,
// 15 S8) must see none of the program's own objects. Every property of the engine's root
// context is therefore set through `set_root_property`, which notes its name; the plugin
// window's context shadows each noted name with null when it opens, so a program object added
// later is hidden at once, with no list to keep in step.
// test/unit/test_plugin_window_context.py fails on any other `rootContext()->setContextProperty`.
#pragma once

#include <QtCore/QSet>
#include <QtCore/QString>
#include <QtCore/QVariant>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>

namespace gremlin_root_context {

// The names set on a root context so far (the GUI thread sets and reads them).
inline QSet<QString>& names()
{
    static QSet<QString> noted;
    return noted;
}

inline void set_root_property(QQmlEngine* engine, const QString& name, const QVariant& value)
{
    names().insert(name);
    engine->rootContext()->setContextProperty(name, value);
}

inline void set_root_property(QQmlEngine* engine, const QString& name, QObject* object)
{
    names().insert(name);
    engine->rootContext()->setContextProperty(name, object);
}

}
