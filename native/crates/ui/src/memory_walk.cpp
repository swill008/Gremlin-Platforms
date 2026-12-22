// SPDX-License-Identifier: GPL-3.0-only
// 01 S216: the per-window memory walk (see include/gremlin_ui_memory_walk.h); the Rust side is
// src/memory_walk.rs. Asked for only: no signal is connected and nothing is kept between walks
// (off means off, S214).
#include "gremlin_ui_memory_walk.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QElapsedTimer>
#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QList>
#include <QtCore/QMetaObject>
#include <QtCore/QRectF>
#include <QtCore/QRegularExpression>
#include <QtCore/QRunnable>
#include <QtCore/QSemaphore>
#include <QtCore/QSize>
#include <QtCore/QStringList>
#include <QtCore/QThread>
#include <QtCore/QUrl>
#include <QtCore/QVariant>
#include <QtGui/QGuiApplication>
#include <QtGui/QScreen>
#include <QtGui/QWindow>
#include <QtQml/QJSValue>
#include <QtQml/QQmlContext>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuick/qsgrendererinterface.h>

#include <algorithm>
#include <atomic>
#include <memory>
#include <utility>
#include <vector>

namespace {

// The longest the walk waits for one window's render thread to read its graphics device.
constexpr int kDeviceWaitMs = 250;
// Image.Ready.
constexpr int kImageReady = 1;
// Every picture is counted as 4 bytes a pixel, core's rule (trace_memory.rs, contract 3.3).
constexpr quint64 kBytesPerPixel = 4;

// ---- The graphics device, read on the render thread ------------------------------------

// What one render job read: the window's graphics device as a number (never used as a pointer).
struct DeviceRead {
    std::atomic<quintptr> device{0};
    QSemaphore done;
};

// Reads `getResource(window, DeviceResource)` on the window's render thread, where Qt documents
// it (the safe read). Deleted unrun (the window stopped being exposed), it still lets the walk go
// on.
class DeviceJob final : public QRunnable {
public:
    DeviceJob(QQuickWindow* window, std::shared_ptr<DeviceRead> read)
        : window_(window), read_(std::move(read))
    {
    }
    ~DeviceJob() override
    {
        if (!ran_) {
            read_->done.release();
        }
    }
    DeviceJob(const DeviceJob&) = delete;
    DeviceJob& operator=(const DeviceJob&) = delete;

    void run() override
    {
        QSGRendererInterface* rif = window_->rendererInterface();
        void* device = rif != nullptr
                           ? rif->getResource(window_, QSGRendererInterface::DeviceResource)
                           : nullptr;
        read_->device.store(reinterpret_cast<quintptr>(device));
        ran_ = true;
        read_->done.release();
    }

private:
    QQuickWindow* window_;
    std::shared_ptr<DeviceRead> read_;
    bool ran_ = false;
};

// The window's graphics device as a number, 0 when it could not be read in time.
quintptr device_of(QQuickWindow* window)
{
    auto read = std::make_shared<DeviceRead>();
    // Qt owns and deletes the job (run or not).
    window->scheduleRenderJob(new DeviceJob(window, read), QQuickWindow::NoStage);
    if (!read->done.tryAcquire(1, kDeviceWaitMs)) {
        return 0;
    }
    return read->device.load();
}

QString api_name(QSGRendererInterface::GraphicsApi api)
{
    switch (api) {
    case QSGRendererInterface::Software:
        return QStringLiteral("Software");
    case QSGRendererInterface::OpenVG:
        return QStringLiteral("OpenVG");
    case QSGRendererInterface::OpenGL:
        return QStringLiteral("OpenGL");
    case QSGRendererInterface::Direct3D11:
        return QStringLiteral("Direct3D 11");
    case QSGRendererInterface::Direct3D12:
        return QStringLiteral("Direct3D 12");
    case QSGRendererInterface::Vulkan:
        return QStringLiteral("Vulkan");
    case QSGRendererInterface::Metal:
        return QStringLiteral("Metal");
    case QSGRendererInterface::Null:
        return QStringLiteral("Null");
    default:
        return QStringLiteral("Unknown");
    }
}

// ---- The item tree ------------------------------------------------------------------------

// The type's name without the suffix QML gives its own types ("StatusCard_QMLTYPE_12",
// "QQuickItem_QML_3").
QString type_name(const QObject* obj)
{
    static const QRegularExpression suffix(QStringLiteral("(_QML(TYPE)?_\\d+)+$"));
    QString name = QString::fromLatin1(obj->metaObject()->className());
    name.remove(suffix);
    return name;
}

bool is_text(const QObject* obj)
{
    return obj->inherits("QQuickText") || obj->inherits("QQuickTextEdit")
           || obj->inherits("QQuickTextInput");
}

// A picture's file as the lines show it: a local file by its last three path parts (no user
// folder in a trace), a data URL as "data:", anything else as its URL.
QString file_text(const QUrl& url)
{
    if (url.isLocalFile()) {
        const QStringList parts = url.toLocalFile().split(u'/', Qt::SkipEmptyParts);
        return parts.mid(std::max<qsizetype>(0, parts.size() - 3)).join(u'/');
    }
    if (url.scheme() == QLatin1String("data")) {
        return QStringLiteral("data:");
    }
    return url.toString();
}

qint64 area(const QSize& size)
{
    return static_cast<qint64>(size.width()) * size.height();
}

struct Picture {
    QString file;
    QSize decoded;
    QSize shown;
    int uses = 0;
};

// A loaded picture item's file, decoded size and shown size; false for anything else. File: the
// source resolved against the item's QML file, as Qt's loader resolves it (Qt 6 keeps a url
// property as written, so "icon.png" alone would lose its folder and merge with any other
// "icon.png"). Decoded: `sourceSize`, which Qt answers with the loaded size for any side QML did
// not set (the implicit size when it has none). Shown: the painted size (the item's size
// without one) in the scene, times the window's device pixel ratio.
bool read_picture(QQuickItem* item, qreal dpr, Picture& out)
{
    if (!item->inherits("QQuickImageBase") || item->property("status").toInt() != kImageReady) {
        return false;
    }
    QUrl source = item->property("source").toUrl();
    if (source.isEmpty()) {
        return false;
    }
    if (const QQmlContext* context = qmlContext(item); context != nullptr) {
        source = context->resolvedUrl(source);
    }
    QSize decoded = item->property("sourceSize").toSize();
    if (decoded.width() <= 0 || decoded.height() <= 0) {
        decoded = QSize(qRound(item->implicitWidth()), qRound(item->implicitHeight()));
    }
    if (decoded.width() <= 0 || decoded.height() <= 0) {
        return false;
    }
    const QVariant painted_w = item->property("paintedWidth");
    const QVariant painted_h = item->property("paintedHeight");
    const qreal w = painted_w.isValid() ? painted_w.toReal() : item->width();
    const qreal h = painted_h.isValid() ? painted_h.toReal() : item->height();
    const QSizeF scene = item->mapRectToScene(QRectF(0, 0, w, h)).size();
    out.file = file_text(source);
    out.decoded = decoded;
    out.shown = QSize(qRound(scene.width() * dpr), qRound(scene.height() * dpr));
    out.uses = 1;
    return true;
}

// The pieces under one `gremlinDevice` tag.
struct DeviceGroup {
    int items = 0;
    QHash<QString, QSize> pictures; // file -> decoded size (the largest)
};

struct TreeRead {
    int items = 0;
    int texts = 0;
    QHash<QString, int> types;
    QList<Picture> pictures; // one per file
    QHash<QString, qsizetype> picture_at;
    QHash<QString, DeviceGroup> devices;
    QStringList device_order;
};

void keep_picture(TreeRead& read, const Picture& picture)
{
    const auto found = read.picture_at.constFind(picture.file);
    if (found == read.picture_at.constEnd()) {
        read.picture_at.insert(picture.file, read.pictures.size());
        read.pictures.append(picture);
        return;
    }
    // Qt's picture cache shares one file: one entry, its largest decoded and shown sizes.
    Picture& kept = read.pictures[*found];
    kept.uses += 1;
    if (area(picture.decoded) > area(kept.decoded)) {
        kept.decoded = picture.decoded;
    }
    if (area(picture.shown) > area(kept.shown)) {
        kept.shown = picture.shown;
    }
}

void keep_device(TreeRead& read, const QString& device, const Picture* picture)
{
    auto found = read.devices.find(device);
    if (found == read.devices.end()) {
        read.device_order.append(device);
        found = read.devices.insert(device, DeviceGroup{});
    }
    found->items += 1;
    if (picture != nullptr
        && (!found->pictures.contains(picture->file)
            || area(picture->decoded) > area(found->pictures.value(picture->file)))) {
        found->pictures.insert(picture->file, picture->decoded);
    }
}

// Every item under the content item (not the content item itself); a piece belongs to the
// nearest item up its parent items with a non-empty `gremlinDevice`.
TreeRead read_tree(QQuickItem* content, qreal dpr)
{
    TreeRead read;
    std::vector<std::pair<QQuickItem*, QString>> todo;
    for (QQuickItem* child : content->childItems()) {
        todo.emplace_back(child, QString());
    }
    while (!todo.empty()) {
        auto [item, device] = std::move(todo.back());
        todo.pop_back();
        const QString tag = item->property("gremlinDevice").toString();
        if (!tag.isEmpty()) {
            device = tag;
        }
        read.items += 1;
        read.types[type_name(item)] += 1;
        if (is_text(item)) {
            read.texts += 1;
        }
        Picture picture;
        const bool has_picture = read_picture(item, dpr, picture);
        if (has_picture) {
            keep_picture(read, picture);
        }
        if (!device.isEmpty()) {
            keep_device(read, device, has_picture ? &picture : nullptr);
        }
        for (QQuickItem* child : item->childItems()) {
            todo.emplace_back(child, device);
        }
    }
    return read;
}

// ---- One window -------------------------------------------------------------------------

QJsonArray size_json(const QSize& size)
{
    return QJsonArray{std::max(0, size.width()), std::max(0, size.height())};
}

QJsonArray top_types_json(const QHash<QString, int>& types, int top)
{
    std::vector<std::pair<QString, int>> sorted;
    sorted.reserve(static_cast<size_t>(types.size()));
    for (auto it = types.constBegin(); it != types.constEnd(); ++it) {
        sorted.emplace_back(it.key(), it.value());
    }
    std::sort(sorted.begin(), sorted.end(), [](const auto& a, const auto& b) {
        return a.second != b.second ? a.second > b.second : a.first < b.first;
    });
    QJsonArray out;
    for (const auto& [name, count] : sorted) {
        if (out.size() >= top) {
            break;
        }
        out.append(QJsonObject{{QStringLiteral("type_name"), name},
                               {QStringLiteral("count"), count}});
    }
    return out;
}

QJsonArray pictures_json(QList<Picture> pictures)
{
    std::sort(pictures.begin(), pictures.end(), [](const Picture& a, const Picture& b) {
        return area(a.decoded) != area(b.decoded) ? area(a.decoded) > area(b.decoded)
                                                  : a.file < b.file;
    });
    QJsonArray out;
    for (const Picture& picture : pictures) {
        out.append(QJsonObject{{QStringLiteral("file"), picture.file},
                               {QStringLiteral("decoded"), size_json(picture.decoded)},
                               {QStringLiteral("shown"), size_json(picture.shown)},
                               {QStringLiteral("uses"), picture.uses}});
    }
    return out;
}

QJsonArray devices_json(const TreeRead& read)
{
    QJsonArray out;
    for (const QString& device : read.device_order) {
        const DeviceGroup group = read.devices.value(device);
        quint64 bytes = 0;
        for (const QSize& size : group.pictures) {
            bytes += static_cast<quint64>(area(size)) * kBytesPerPixel;
        }
        out.append(QJsonObject{{QStringLiteral("device"), device},
                               {QStringLiteral("items"), group.items},
                               {QStringLiteral("pictures"), static_cast<int>(group.pictures.size())},
                               {QStringLiteral("decoded_bytes"), static_cast<qint64>(bytes)}});
    }
    return out;
}

// A QML value as plain QVariants (a JavaScript array or object may come back as a QJSValue).
QVariant plain(const QVariant& value)
{
    if (value.metaType() == QMetaType::fromType<QJSValue>()) {
        return value.value<QJSValue>().toVariant();
    }
    return value;
}

// The window root's `gremlinMemoryCopies()` ([{name, chars}]), empty when it has none.
QJsonArray data_copies_json(QQuickWindow* window)
{
    QJsonArray out;
    if (window->metaObject()->indexOfMethod("gremlinMemoryCopies()") < 0) {
        return out;
    }
    QVariant answer;
    if (!QMetaObject::invokeMethod(window, "gremlinMemoryCopies", Qt::DirectConnection,
                                   Q_RETURN_ARG(QVariant, answer))) {
        return out;
    }
    const QVariantList entries = plain(answer).toList();
    for (const QVariant& entry : entries) {
        const QVariantMap map = plain(entry).toMap();
        const QString name = map.value(QStringLiteral("name")).toString();
        if (name.isEmpty()) {
            continue;
        }
        const qint64 chars = std::max<qint64>(0, map.value(QStringLiteral("chars")).toLongLong());
        out.append(QJsonObject{{QStringLiteral("name"), name}, {QStringLiteral("chars"), chars}});
    }
    return out;
}

QString window_title(QQuickWindow* window)
{
    if (!window->title().isEmpty()) {
        return window->title();
    }
    if (!window->objectName().isEmpty()) {
        return window->objectName();
    }
    return type_name(window);
}

struct WindowRead {
    QJsonObject json;
    quintptr device = 0;
    QString device_kind; // set when known without the device ("software", "not drawn", "unknown")
};

WindowRead read_window(QQuickWindow* window, int top_types)
{
    WindowRead read;
    const qreal dpr = window->effectiveDevicePixelRatio();
    const QSGRendererInterface::GraphicsApi api = window->rendererInterface()->graphicsApi();
    if (api == QSGRendererInterface::Software) {
        read.device_kind = QStringLiteral("software");
    } else if (!window->isExposed() || !window->isSceneGraphInitialized()) {
        read.device_kind = QStringLiteral("not drawn");
    } else {
        read.device = device_of(window);
        if (read.device == 0) {
            read.device_kind = QStringLiteral("unknown");
        }
    }
    const TreeRead tree = read_tree(window->contentItem(), dpr);
    read.json = QJsonObject{
        {QStringLiteral("title"), window_title(window)},
        {QStringLiteral("api"), api_name(api)},
        {QStringLiteral("screen"), window->screen() != nullptr ? window->screen()->name() : QString()},
        {QStringLiteral("drawn"),
         QJsonArray{qRound(window->width() * dpr), qRound(window->height() * dpr)}},
        {QStringLiteral("items"), tree.items},
        {QStringLiteral("texts"), tree.texts},
        {QStringLiteral("types"), top_types_json(tree.types, top_types)},
        {QStringLiteral("pictures"), pictures_json(tree.pictures)},
        {QStringLiteral("devices"), devices_json(tree)},
        {QStringLiteral("data_copies"), data_copies_json(window)},
    };
    return read;
}

QString error_json(const QString& why)
{
    return QString::fromUtf8(
        QJsonDocument(QJsonObject{{QStringLiteral("error"), why}}).toJson(QJsonDocument::Compact));
}

} // namespace

QString gremlin_ui_mem_walk(int32_t top_types)
{
    QElapsedTimer clock;
    clock.start();
    auto* app = qobject_cast<QGuiApplication*>(QCoreApplication::instance());
    if (app == nullptr) {
        return error_json(QStringLiteral("no application"));
    }
    if (QThread::currentThread() != app->thread()) {
        return error_json(QStringLiteral("the window walk runs on the window thread only"));
    }
    const int top = std::max(0, static_cast<int>(top_types));
    std::vector<WindowRead> reads;
    for (QWindow* window : QGuiApplication::topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(window);
        if (quick != nullptr && quick->isVisible()) {
            reads.push_back(read_window(quick, top));
        }
    }
    // Own or shared: the same device read in two windows is shared by them.
    QHash<quintptr, int> users;
    for (const WindowRead& read : reads) {
        if (read.device != 0) {
            users[read.device] += 1;
        }
    }
    QJsonArray windows;
    for (WindowRead& read : reads) {
        QString kind = read.device_kind;
        if (kind.isEmpty()) {
            kind = users.value(read.device) > 1 ? QStringLiteral("shared") : QStringLiteral("own");
        }
        read.json.insert(QStringLiteral("device"), kind);
        windows.append(read.json);
    }
    const QJsonObject root{{QStringLiteral("took_ms"), clock.nsecsElapsed() / 1.0e6},
                           {QStringLiteral("windows"), windows}};
    return QString::fromUtf8(QJsonDocument(root).toJson(QJsonDocument::Compact));
}
