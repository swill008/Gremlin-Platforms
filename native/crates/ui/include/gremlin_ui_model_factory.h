// SPDX-License-Identifier: GPL-3.0-only
// ModelFactory (gremlin/ui/model_factory.py): the QML singleton that makes the program's
// types with a QML item as their Qt parent. Defined in src/program_types.cpp.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtQml/QJSValue>

class GremlinModelFactory : public QObject
{
    Q_OBJECT

public:
    explicit GremlinModelFactory(QObject* parent = nullptr);

    // `ModelFactory.create("TypeName", parent, {props})`: the new object, or null after the
    // error went to the system log and into QML as a JavaScript error.
    Q_INVOKABLE QObject* create(const QString& typeName, QObject* parent);
    Q_INVOKABLE QObject* create(const QString& typeName, QObject* parent, const QJSValue& props);

private:
    QObject* fail(const QString& text);
};
