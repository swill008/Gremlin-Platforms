// SPDX-License-Identifier: GPL-3.0-only
// The Qt application of the program (see include/gremlin_app_shim.h).
#include "gremlin_app_shim.h"
#include "gremlin_root_context.h"

#include <QtCore/QByteArray>
#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QEventLoop>
#include <QtCore/QLoggingCategory>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QHash>
#include <QtCore/QPointer>
#include <QtCore/QStandardPaths>
#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <QtCore/QString>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtGui/QDesktopServices>
#include <QtGui/QFont>
#include <QtGui/QFontDatabase>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlError>
#include <QtQml/qqml.h>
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

// The second sink: every warning, critical and fatal message with its Qt type (window.errors).
using LevelSink = void (*)(int, const char*, std::size_t);
std::atomic<LevelSink> g_level_sink{nullptr};

void handler(QtMsgType type, const QMessageLogContext& context, const QString& message)
{
    Sink sink = g_sink.load();
    LevelSink level_sink = g_level_sink.load();
    if (sink == nullptr && level_sink == nullptr)
        return;
    // The line as Qt itself writes it to the error stream (QT_MESSAGE_PATTERN, or the
    // default "category: message" with no category for "default").
    const QByteArray line = qFormatLogMessage(type, context, message).toUtf8();
    if (level_sink != nullptr && (type == QtWarningMsg || type == QtCriticalMsg || type == QtFatalMsg))
        level_sink(static_cast<int>(type), line.constData(), static_cast<std::size_t>(line.size()));
    if (sink != nullptr)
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

bool app_clipboard_set_text(rust::Str value)
{
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr)
        return false;
    QGuiApplication::clipboard()->setText(text(value));
    return true;
}

rust::String app_setup(rust::Str app_user_model_id, rust::Str icon_path, rust::Str display_name,
                       rust::Str organization, rust::Str domain, rust::Str name,
                       rust::Str font_family, int font_pixel_size, rust::Str icons_font_path)
{
    if (g_app == nullptr)
        return rust::String("no application");
    // Only the program's own rule; the Trace tab's Qt categories add theirs later through
    // qt_logging_rules (qt_categories.rs).
    qt_logging_rules(rust::Str("qt.qml.binding.removal.info=true"));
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

bool app_events_turn()
{
    if (QCoreApplication::instance() == nullptr)
        return true;
    if (QCoreApplication::closingDown())
        return false;
    QCoreApplication::processEvents(QEventLoop::ExcludeUserInputEvents);
    return true;
}

void app_quit_later()
{
    QMetaObject::invokeMethod(QCoreApplication::instance(), "quit", Qt::QueuedConnection);
}

void app_exit_later()
{
    QCoreApplication* app = QCoreApplication::instance();
    if (app == nullptr)
        return;
    QMetaObject::invokeMethod(app, [] { QCoreApplication::exit(0); }, Qt::QueuedConnection);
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

void message_recorder_install(std::size_t sink)
{
    g_level_sink.store(reinterpret_cast<LevelSink>(sink));
}

void message_handler_remove()
{
    qInstallMessageHandler(g_previous);
    g_previous = nullptr;
    g_sink.store(nullptr);
    g_level_sink.store(nullptr);
}

void qt_info(rust::Str message)
{
    qInfo().noquote() << text(message);
}

// ---- The QML engine (Python `JoystickGremlinApp.__init__`'s engine steps) ----------------

std::size_t engine_create(const rust::Vec<rust::String>& import_paths, rust::Str style_qml,
                          const rust::Vec<rust::String>& search_paths)
{
    if (g_app == nullptr)
        return 0;
    auto* engine = new QQmlApplicationEngine();
    for (const auto& path : import_paths)
        engine->addImportPath(QString::fromUtf8(path.data(), static_cast<qsizetype>(path.size())));
    if (style_qml.size() > 0)
        qmlRegisterSingletonType(QUrl::fromLocalFile(text(style_qml)), "Gremlin.Style", 1, 0,
                                 "Style");
    for (const auto& pair : search_paths) {
        const QString entry = QString::fromUtf8(pair.data(), static_cast<qsizetype>(pair.size()));
        const qsizetype at = entry.indexOf(QLatin1Char('='));
        if (at > 0)
            QDir::addSearchPath(entry.left(at), entry.mid(at + 1));
    }
    return reinterpret_cast<std::size_t>(static_cast<QObject*>(engine));
}

int engine_load(std::size_t engine, rust::Str qml_file, rust::String& errors)
{
    auto* e = qobject_cast<QQmlApplicationEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr)
        return -1;
    const qsizetype before = e->rootObjects().size();
    QStringList collected;
    // Main.qml's errors, for the message if it fails (01 S15); collected during the load only.
    const auto connection = QObject::connect(
        e, &QQmlEngine::warnings, e, [&collected](const QList<QQmlError>& warnings) {
            for (const QQmlError& warning : warnings)
                collected.append(warning.toString());
        });
    e->load(QUrl::fromLocalFile(text(qml_file)));
    QObject::disconnect(connection);
    const QByteArray joined = collected.join(QLatin1Char('\n')).toUtf8();
    errors = rust::String(joined.constData(), static_cast<std::size_t>(joined.size()));
    return static_cast<int>(e->rootObjects().size() - before);
}

void engine_set_context_text(std::size_t engine, rust::Str name, rust::Str value)
{
    auto* e = qobject_cast<QQmlEngine*>(reinterpret_cast<QObject*>(engine));
    if (e != nullptr)
        gremlin_root_context::set_root_property(e, text(name), QVariant(text(value)));
}

void engine_set_context_object(std::size_t engine, rust::Str name, std::size_t object)
{
    auto* e = qobject_cast<QQmlEngine*>(reinterpret_cast<QObject*>(engine));
    if (e != nullptr)
        gremlin_root_context::set_root_property(e, text(name), reinterpret_cast<QObject*>(object));
}

std::size_t engine_root_window(std::size_t engine)
{
    auto* e = qobject_cast<QQmlApplicationEngine*>(reinterpret_cast<QObject*>(engine));
    if (e == nullptr)
        return 0;
    for (QObject* root : e->rootObjects()) {
        if (auto* window = qobject_cast<QWindow*>(root))
            return reinterpret_cast<std::size_t>(window);
    }
    return 0;
}

void open_local_folder(rust::Str folder)
{
    QDesktopServices::openUrl(QUrl::fromLocalFile(text(folder)));
}

void qt_logging_rules(rust::Str rules)
{
    // Replaces the rules set before; QT_LOGGING_RULES set outside still applies after them.
    QLoggingCategory::setFilterRules(text(rules));
}

void env_set(rust::Str name, rust::Str value)
{
    const QByteArray key = text(name).toUtf8();
    qputenv(key.constData(), text(value).toUtf8());
}

rust::String pictures_location()
{
    const QByteArray path =
        QStandardPaths::writableLocation(QStandardPaths::PicturesLocation).toUtf8();
    return rust::String(path.constData(), static_cast<std::size_t>(path.size()));
}

bool clipboard_changed_connect(std::size_t sink)
{
    if (qobject_cast<QGuiApplication*>(QCoreApplication::instance()) == nullptr)
        return false;
    auto* callback = reinterpret_cast<void (*)()>(sink);
    QObject::connect(QGuiApplication::clipboard(), &QClipboard::dataChanged, qApp,
                     [callback]() { callback(); });
    return true;
}

rust::String desktop_location()
{
    const QByteArray path =
        QStandardPaths::writableLocation(QStandardPaths::DesktopLocation).toUtf8();
    return rust::String(path.constData(), static_cast<std::size_t>(path.size()));
}

// ---- Program plugins (15 S8) ------------------------------------------------------------------

namespace {

// The open plugin windows by placement name (`plugin-<id>`): a second open raises the first.
QHash<QString, QPointer<QWindow>>& plugin_windows()
{
    static QHash<QString, QPointer<QWindow>> windows;
    return windows;
}

void set_errors(rust::String& errors, const QStringList& lines)
{
    const QByteArray joined = lines.join(QLatin1Char('\n')).toUtf8();
    errors = rust::String(joined.constData(), static_cast<std::size_t>(joined.size()));
}

}

bool engine_open_plugin_window(std::size_t engine, rust::Str qml_file, std::size_t bridge,
                               rust::Str placement_name, rust::String& errors)
{
    auto* e = qobject_cast<QQmlEngine*>(reinterpret_cast<QObject*>(engine));
    auto* plugin = reinterpret_cast<QObject*>(bridge);
    if (e == nullptr || plugin == nullptr) {
        set_errors(errors, {QStringLiteral("No QML engine for the plugin's window.")});
        return false;
    }
    const QString name = text(placement_name);
    if (QWindow* open = plugin_windows().value(name).data()) {
        // Already open: raised, and the new bridge isn't needed.
        plugin->deleteLater();
        open->show();
        open->raise();
        open->requestActivate();
        set_errors(errors, {});
        return true;
    }
    QStringList collected;
    const auto connection = QObject::connect(
        e, &QQmlEngine::warnings, e, [&collected](const QList<QQmlError>& warnings) {
            for (const QQmlError& warning : warnings)
                collected.append(warning.toString());
        });
    QQmlComponent component(e, QUrl::fromLocalFile(text(qml_file)),
                            QQmlComponent::PreferSynchronous);
    if (component.isError() || !component.isReady()) {
        // The file and line of each error, not only the log (15 S8).
        for (const QQmlError& error : component.errors())
            collected.append(error.toString());
        if (collected.isEmpty())
            collected.append(QStringLiteral("The plugin's window file could not be read."));
        QObject::disconnect(connection);
        set_errors(errors, collected);
        return false;
    }
    // Its own context: every property of the root context shadowed with null (the list is
    // read now, from what was set on the root context: a program object added later is
    // hidden too), then the bridge as `plugin`.
    auto* context = new QQmlContext(e->rootContext());
    for (const QString& hidden : gremlin_root_context::names())
        context->setContextProperty(hidden, QVariant::fromValue<QObject*>(nullptr));
    context->setContextProperty(QStringLiteral("plugin"), plugin);
    QObject* object = component.create(context);
    if (object == nullptr) {
        for (const QQmlError& error : component.errors())
            collected.append(error.toString());
        QObject::disconnect(connection);
        delete context;
        set_errors(errors, collected);
        return false;
    }
    QObject::disconnect(connection);
    auto* window = qobject_cast<QWindow*>(object);
    if (window == nullptr) {
        collected.append(QStringLiteral("%1: the plugin's window file must make a window "
                                        "(ApplicationWindow or Window).")
                             .arg(text(qml_file)));
        delete object;
        delete context;
        set_errors(errors, collected);
        return false;
    }
    // The window owns its context and the bridge; closing it deletes all three.
    QQmlEngine::setObjectOwnership(window, QQmlEngine::CppOwnership);
    context->setParent(window);
    plugin->setParent(window);
    window->setObjectName(name);
    plugin_windows().insert(name, QPointer<QWindow>(window));
    QObject::connect(window, &QWindow::visibleChanged, window, [window, name](bool visible) {
        if (!visible) {
            plugin_windows().remove(name);
            window->deleteLater();
        }
    });
    window->show();
    window->raise();
    window->requestActivate();
    // Warnings while it was made (a binding to something missing) go back too.
    set_errors(errors, collected);
    return true;
}

rust::String file_move_to_trash(rust::Str path)
{
    QString in_trash;
    if (QFile::moveToTrash(text(path), &in_trash))
        return rust::String();
    return rust::String(QStringLiteral("Windows did not move %1 to the Recycle Bin.")
                            .arg(text(path))
                            .toStdString());
}

}
