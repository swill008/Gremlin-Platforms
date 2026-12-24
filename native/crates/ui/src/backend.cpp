// SPDX-License-Identifier: GPL-3.0-only
// Factory and QML/JavaScript helpers for Backend (src/backend_model.rs).
#include "gremlin_ui_backend.h"
#include "gremlin_ui_registry.h"
#include "gremlin_ui/src/backend_model.cxxqt.h"

#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QJsonValue>
#include <QtCore/QMetaMethod>
#include <QtCore/QMetaObject>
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
                           bool with_argument, const QString& second, bool with_second)
{
    QJSValue fn = function.value<QJSValue>();
    QJSValueList args;
    if (with_argument) {
        args << QJSValue(argument);
    }
    if (with_second) {
        args << QJSValue(second);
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

bool gremlin_ui_object_emit(std::size_t address, const QString& name, const QStringList& args)
{
    auto* object = reinterpret_cast<QObject*>(address);
    if (object == nullptr) {
        return false;
    }
    const QMetaObject* meta = object->metaObject();
    const QByteArray wanted = name.toUtf8();
    for (int i = meta->methodOffset(); i < meta->methodCount(); ++i) {
        QMetaMethod method = meta->method(i);
        if (method.methodType() != QMetaMethod::Signal || method.name() != wanted
            || method.parameterCount() != args.size()) {
            continue;
        }
        // Each argument as the signal's parameter type (at most two: the Backend's signals).
        QVariant values[2];
        for (int p = 0; p < args.size() && p < 2; ++p) {
            const int type = method.parameterType(p);
            if (type == QMetaType::Bool) {
                values[p] = QVariant(args.at(p) == QStringLiteral("True"));
            } else if (type == QMetaType::Int) {
                values[p] = QVariant(args.at(p).toInt());
            } else {
                values[p] = QVariant(args.at(p));
            }
        }
        QGenericArgument a0, a1;
        if (args.size() > 0) {
            a0 = QGenericArgument(values[0].typeName(), values[0].constData());
        }
        if (args.size() > 1) {
            a1 = QGenericArgument(values[1].typeName(), values[1].constData());
        }
        if (args.size() > 2) {
            return false;
        }
        return method.invoke(object, Qt::DirectConnection, a0, a1);
    }
    return false;
}
