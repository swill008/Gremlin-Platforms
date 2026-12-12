// SPDX-License-Identifier: GPL-3.0-only
// The Qt application of the program (see include/gremlin_app_shim.h).
#include "gremlin_app_shim.h"

#include <QtCore/QByteArray>
#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QLoggingCategory>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtGui/QFont>
#include <QtGui/QFontDatabase>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QWindow>
#include <QtQuick/QQuickWindow>
#include <QtWidgets/QApplication>
#include <atomic>
#include <string>
#include <vector>
#include <windows.h>
#include <shobjidl.h>

#pragma comment(lib, "shell32.lib")

namespace gremlin_app_shim {

namespace {

QString text(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

// QApplication keeps a reference to argc and argv: they live as long as the process.
int g_argc = 0;
std::vector<QByteArray> g_arg_bytes;
std::vector<char*> g_argv;
QApplication* g_app = nullptr;

using Sink = void (*)(const char*, std::size_t);
std::atomic<Sink> g_sink{nullptr};
QtMessageHandler g_previous = nullptr;

void handler(QtMsgType type, const QMessageLogContext& context, const QString& message)
{
    Sink sink = g_sink.load();
    if (sink == nullptr)
        return;
    // The line as Qt itself writes it to the error stream (QT_MESSAGE_PATTERN, or the
    // default "category: message" with no category for "default").
    const QByteArray line = qFormatLogMessage(type, context, message).toUtf8();
    sink(line.constData(), static_cast<std::size_t>(line.size()));
}

}

std::size_t app_create(const rust::Vec<rust::String>& args, bool windows_scaling_off,
                       rust::Str platform)
{
    if (QCoreApplication::instance() != nullptr)
        return 0;
    if (windows_scaling_off)
        qputenv("QT_ENABLE_HIGHDPI_SCALING", "0");
    if (!platform.empty())
        qputenv("QT_QPA_PLATFORM", text(platform).toUtf8());
    g_arg_bytes.clear();
    g_argv.clear();
    for (const auto& a : args)
        g_arg_bytes.push_back(QByteArray(a.data(), static_cast<qsizetype>(a.size())));
    for (auto& b : g_arg_bytes)
        g_argv.push_back(b.data());
    g_argv.push_back(nullptr);
    g_argc = static_cast<int>(g_arg_bytes.size());
    g_app = new QApplication(g_argc, g_argv.data());
    return reinterpret_cast<std::size_t>(g_app);
}

rust::String app_platform_name()
{
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr)
        return rust::String();
    return rust::String(QGuiApplication::platformName().toStdString());
}

rust::String app_setup(rust::Str app_user_model_id, rust::Str icon_path, rust::Str display_name,
                       rust::Str organization, rust::Str domain, rust::Str name,
                       rust::Str font_family, int font_pixel_size, rust::Str icons_font_path)
{
    if (g_app == nullptr)
        return rust::String("no application");
    QLoggingCategory::setFilterRules(QStringLiteral("qt.qml.binding.removal.info=true"));
    QQuickWindow::setTextRenderType(QQuickWindow::NativeTextRendering);
    const std::wstring id = text(app_user_model_id).toStdWString();
    SetCurrentProcessExplicitAppUserModelID(id.c_str());
    g_app->setWindowIcon(QIcon(text(icon_path)));
    g_app->setApplicationDisplayName(text(display_name));
    g_app->setOrganizationName(text(organization));
    g_app->setOrganizationDomain(text(domain));
    g_app->setApplicationName(text(name));
    QFont font(text(font_family));
    font.setPixelSize(font_pixel_size);
    g_app->setFont(font);
    if (!icons_font_path.empty() && QFontDatabase::addApplicationFont(text(icons_font_path)) < 0)
        return rust::String("Failed to load BootstrapIcons");
    return rust::String();
}

int app_exec()
{
    return QApplication::exec();
}

void app_quit_later()
{
    QMetaObject::invokeMethod(QCoreApplication::instance(), "quit", Qt::QueuedConnection);
}

void app_hide_and_destroy_windows()
{
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow* window : windows) {
        window->hide();
        window->destroy();
    }
}

void app_send_deferred_deletes()
{
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

bool object_delete_later(std::size_t object)
{
    auto* o = reinterpret_cast<QObject*>(object);
    if (o == nullptr)
        return false;
    o->deleteLater();
    return true;
}

void app_delete()
{
    delete g_app;
    g_app = nullptr;
}

void message_handler_install(std::size_t sink)
{
    g_sink.store(reinterpret_cast<Sink>(sink));
    g_previous = qInstallMessageHandler(handler);
}

void message_handler_remove()
{
    qInstallMessageHandler(g_previous);
    g_previous = nullptr;
    g_sink.store(nullptr);
}

void qt_info(rust::Str message)
{
    qInfo().noquote() << text(message);
}

}
