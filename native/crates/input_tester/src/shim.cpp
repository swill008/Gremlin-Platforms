// SPDX-License-Identifier: GPL-3.0-only
// C++ helpers for the Qt calls the Input Tester needs that cxx-qt-lib does not bind.
#include "gremlin_tester_shim.h"

#include "gremlin_input_tester/src/qt_model.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QObject>
#include <QtCore/QStringList>
#include <QtCore/qlogging.h>
#include <cstdio>
#include <QtCore/QString>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtGui/QDesktopServices>
#include <QtGui/QGuiApplication>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQml/qqml.h>

namespace gremlin_tester_shim {

static QString text(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

InputTesterModel* new_model()
{
    return new InputTesterModel();
}

void register_style(rust::Str path)
{
    qmlRegisterSingletonType(QUrl::fromLocalFile(text(path)), "Gremlin.Style", 1, 0, "Style");
}

bool set_context_property(std::size_t engine, rust::Str name, std::size_t object)
{
    auto* e = qobject_cast<QQmlEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr)
        return false;
    e->rootContext()->setContextProperty(text(name), reinterpret_cast<QObject*>(object));
    return true;
}

bool load_window(std::size_t engine, rust::Str path)
{
    auto* e = qobject_cast<QQmlApplicationEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr)
        return false;
    e->load(QUrl::fromLocalFile(text(path)));
    return true;
}

std::size_t root_object_count(std::size_t engine)
{
    auto* e = qobject_cast<QQmlApplicationEngine*>(reinterpret_cast<QObject*>(engine));
    return e == nullptr ? 0 : static_cast<std::size_t>(e->rootObjects().size());
}

rust::String root_text_property(std::size_t engine, rust::Str name)
{
    auto* e = qobject_cast<QQmlApplicationEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr || e->rootObjects().isEmpty())
        return rust::String();
    const QByteArray key = text(name).toUtf8();
    return rust::String(e->rootObjects().first()->property(key.constData()).toString().toStdString());
}

static QStringList g_messages;

static void handler(QtMsgType, const QMessageLogContext&, const QString& message)
{
    g_messages.append(message);
    fprintf(stderr, "%s\n", message.toLocal8Bit().constData());
}

void install_message_handler()
{
    qInstallMessageHandler(handler);
}

rust::String take_messages()
{
    const QString all = g_messages.join(QLatin1Char('\n'));
    g_messages.clear();
    return rust::String(all.toStdString());
}

void quit_application()
{
    QCoreApplication::quit();
}

void set_clipboard_text(rust::Str s)
{
    if (auto* clipboard = QGuiApplication::clipboard())
        clipboard->setText(text(s));
}

bool open_folder(rust::Str path)
{
    return QDesktopServices::openUrl(QUrl::fromLocalFile(text(path)));
}

}
