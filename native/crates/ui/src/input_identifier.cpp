// SPDX-License-Identifier: GPL-3.0-only
// Factory and direct delivery for InputIdentifier (src/input_identifier_model.rs).
#include "gremlin_ui_identifier.h"
#include "gremlin_ui/src/input_identifier_model.cxxqt.h"

#include <QtCore/QMetaObject>
#include <QtCore/QDebug>
#include <QtQml/QJSEngine>
#include <QtQml/QQmlEngine>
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

InputIdentifier* gremlin_ui_new_identifier(std::size_t parent)
{
    auto* identifier = new InputIdentifier();
    if (parent != 0) {
        identifier->setParent(reinterpret_cast<QObject*>(parent));
    }
    return identifier;
}

void gremlin_ui_identifier_register(const InputIdentifier& identifier)
{
    std::lock_guard<std::mutex> hold(g_lock);
    auto& list = live();
    list.erase(std::remove_if(list.begin(), list.end(),
                              [](const QPointer<QObject>& e) { return e.isNull(); }),
               list.end());
    list.push_back(QPointer<QObject>(const_cast<InputIdentifier*>(&identifier)));
}

void gremlin_ui_identifiers_names_changed()
{
    std::vector<QPointer<QObject>> copy;
    {
        std::lock_guard<std::mutex> hold(g_lock);
        copy = live();
    }
    for (const auto& entry : copy) {
        // A handler for an earlier identifier may have deleted this one: the QPointer says so.
        if (QObject* object = entry.data()) {
            QMetaObject::invokeMethod(object, "changed", Qt::DirectConnection);
        }
    }
}

void gremlin_ui_identifier_raise(const InputIdentifier& identifier, const QString& property,
                                 const QString& message)
{
    // PySide's own text for a Python property getter that raised.
    qWarning().noquote() << QString("libpyside: An error occurred executing the property "
                                    "metacall ReadProperty on property \"%1\" of %2/%3")
                                .arg(property, QString("InputIdentifier"),
                                     QString("0x%1").arg(reinterpret_cast<quintptr>(&identifier),
                                                         0, 16));
    // An object handed to QML (a context property, a property value) has a JS wrapper in
    // the engine that reads it; one QML made itself has a QML context.
    QJSEngine* engine = qjsEngine(&identifier);
    if (engine == nullptr) {
        engine = qmlEngine(&identifier);
    }
    if (engine != nullptr) {
        engine->throwError(message);
    }
}

void gremlin_ui_delete_later(std::size_t address)
{
    if (auto* object = reinterpret_cast<QObject*>(address)) {
        object->deleteLater();
    }
}

void gremlin_ui_identifier_set_fields(std::size_t address, const QStringList& fields)
{
    if (auto* object = reinterpret_cast<QObject*>(address)) {
        object->setProperty("fields", fields);
    }
}

QStringList gremlin_ui_identifier_get_fields(std::size_t address)
{
    auto* object = reinterpret_cast<QObject*>(address);
    return object != nullptr ? object->property("fields").toStringList() : QStringList();
}
