// SPDX-License-Identifier: GPL-3.0-only
// Factory and QML/JavaScript helpers for Backend (src/backend_model.rs).
#include "gremlin_ui_backend.h"
#include "gremlin_ui_registry.h"
#include "gremlin_ui/src/backend_model.cxxqt.h"

#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtQml/QJSValue>

Backend* gremlin_ui_new_backend(std::size_t parent)
{
    auto* model = new Backend();
    if (parent != 0) {
        model->setParent(reinterpret_cast<QObject*>(parent));
    }
    return model;
}

void gremlin_ui_backend_raise(const Backend& object, const QString& property,
                              const QString& message)
{
    gremlin_ui_registry_raise(object, QString("Backend"), property, message);
}

QString gremlin_ui_js_call(const QVariant& function, const QString& argument,
                           bool with_argument)
{
    QJSValue fn = function.value<QJSValue>();
    QJSValueList args;
    if (with_argument) {
        args << QJSValue(argument);
    }
    QJSValue value = fn.call(args);
    QJsonObject out;
    out["error"] = value.isError();
    out["text"] = value.toString();
    out["bool"] = value.toBool();
    QVariant variant = value.toVariant();
    if (variant.isValid()) {
        out["variant"] = QJsonValue::fromVariant(variant);
    }
    return QString::fromUtf8(QJsonDocument(out).toJson(QJsonDocument::Compact));
}

bool gremlin_ui_js_callable(const QVariant& function)
{
    return function.value<QJSValue>().isCallable();
}

QVariant gremlin_ui_json_variant(const QString& json)
{
    return QJsonDocument::fromJson(json.toUtf8()).toVariant();
}
