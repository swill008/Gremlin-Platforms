// SPDX-License-Identifier: GPL-3.0-only
// 01 S231: Qt's graphics statistics per window (see include/gremlin_ui_graphics_stats.h); the Rust
// side is src/graphics_stats.rs. Asked for only (a window event while Memory > Windows is
// selected, or `perf.memory {windows}`): no signal is connected and nothing is kept between calls
// (off means off, S214).
//
// QRhi is Qt's semi-public graphics layer: its header lives under QtGui's private include folder
// (`<qt>/include/QtGui/<version>/QtGui`), which the crate's build script adds (the Qt version is
// pinned).
#include "gremlin_ui_graphics_stats.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QObject>
#include <QtCore/QRegularExpression>
#include <QtCore/QRunnable>
#include <QtCore/QSemaphore>
#include <QtCore/QThread>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQuick/QQuickWindow>
#include <rhi/qrhi.h>

#include <memory>
#include <utility>
#include <vector>

namespace {

// The longest the call waits for one window's render thread to read its statistics.
constexpr int kStatsWaitMs = 250;

// What one render job read.
struct StatsRead {
    bool has_rhi = false;
    QString backend;
    QRhiStats stats;
    QSemaphore done;
};

// Reads the statistics on the window's render thread, where the QRhi is used. Deleted unrun (the
// window stopped being exposed), it still lets the call go on.
class StatsJob final : public QRunnable {
public:
    StatsJob(QQuickWindow* window, std::shared_ptr<StatsRead> read)
        : window_(window), read_(std::move(read))
    {
    }
    ~StatsJob() override
    {
        if (!ran_) {
            read_->done.release();
        }
    }
    StatsJob(const StatsJob&) = delete;
    StatsJob& operator=(const StatsJob&) = delete;

    void run() override
    {
        QRhi* rhi = window_->rhi();
        if (rhi != nullptr) {
            read_->has_rhi = true;
            read_->backend = QString::fromLatin1(rhi->backendName());
            read_->stats = rhi->statistics();
        }
        ran_ = true;
        read_->done.release();
    }

private:
    QQuickWindow* window_;
    std::shared_ptr<StatsRead> read_;
    bool ran_ = false;
};

// The same title rule as the window walk (memory_walk.cpp), so each window's figures meet its
// line: the title, else the object name, else the type's name without QML's suffix.
QString window_title(QQuickWindow* window)
{
    if (!window->title().isEmpty()) {
        return window->title();
    }
    if (!window->objectName().isEmpty()) {
        return window->objectName();
    }
    static const QRegularExpression suffix(QStringLiteral("(_QML(TYPE)?_\\d+)+$"));
    QString name = QString::fromLatin1(window->metaObject()->className());
    name.remove(suffix);
    return name;
}

QJsonObject not_reported()
{
    return QJsonObject{{QStringLiteral("reported"), false},
                       {QStringLiteral("allocators"), QJsonArray()},
                       {QStringLiteral("blocks"), 0},
                       {QStringLiteral("buffers"), 0},
                       {QStringLiteral("used_bytes"), 0},
                       {QStringLiteral("unused_bytes"), 0}};
}

// Qt's numbers as core's GraphicsStats. Qt fills the allocator figures on Vulkan and Direct3D 12
// only, and the video memory total on Direct3D 12 only: all zero means "none reported".
QJsonObject stats_json(const StatsRead& read)
{
    const QRhiStats& s = read.stats;
    const bool allocator = s.blockCount != 0 || s.allocCount != 0 || s.usedBytes != 0
                           || s.unusedBytes != 0;
    const bool video = s.totalUsageBytes != 0;
    if (!read.has_rhi || (!allocator && !video)) {
        return not_reported();
    }
    QJsonArray allocators;
    if (allocator) {
        allocators.append(QJsonObject{
            {QStringLiteral("name"), read.backend + QStringLiteral(" memory allocator")},
            {QStringLiteral("bytes"), static_cast<qint64>(s.usedBytes + s.unusedBytes)}});
    }
    if (video) {
        allocators.append(QJsonObject{
            {QStringLiteral("name"), read.backend + QStringLiteral(" video memory (all resources)")},
            {QStringLiteral("bytes"), static_cast<qint64>(s.totalUsageBytes)}});
    }
    return QJsonObject{{QStringLiteral("reported"), true},
                       {QStringLiteral("allocators"), allocators},
                       {QStringLiteral("blocks"), static_cast<qint64>(s.blockCount)},
                       {QStringLiteral("buffers"), static_cast<qint64>(s.allocCount)},
                       {QStringLiteral("used_bytes"), static_cast<qint64>(s.usedBytes)},
                       {QStringLiteral("unused_bytes"), static_cast<qint64>(s.unusedBytes)}};
}

QJsonObject read_window(QQuickWindow* window)
{
    if (!window->isExposed() || !window->isSceneGraphInitialized()) {
        return not_reported();
    }
    auto read = std::make_shared<StatsRead>();
    // Qt owns and deletes the job (run or not).
    window->scheduleRenderJob(new StatsJob(window, read), QQuickWindow::NoStage);
    if (!read->done.tryAcquire(1, kStatsWaitMs)) {
        // Not read in time: the job may still run later and write into `read`, which the job
        // keeps alive; nothing here reads it.
        return not_reported();
    }
    return stats_json(*read);
}

QString empty_list()
{
    return QStringLiteral("[]");
}

} // namespace

QString gremlin_ui_graphics_stats()
{
    auto* app = qobject_cast<QGuiApplication*>(QCoreApplication::instance());
    if (app == nullptr || QThread::currentThread() != app->thread()) {
        return empty_list();
    }
    QJsonArray windows;
    for (QWindow* window : QGuiApplication::topLevelWindows()) {
        auto* quick = qobject_cast<QQuickWindow*>(window);
        if (quick != nullptr && quick->isVisible()) {
            windows.append(QJsonObject{{QStringLiteral("title"), window_title(quick)},
                                       {QStringLiteral("stats"), read_window(quick)}});
        }
    }
    return QString::fromUtf8(QJsonDocument(windows).toJson(QJsonDocument::Compact));
}
