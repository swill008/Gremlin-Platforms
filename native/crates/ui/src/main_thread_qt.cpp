// SPDX-License-Identifier: GPL-3.0-only
// The notice hub's way to the Qt main thread (src/main_thread_qt.rs).
#include "gremlin_ui_main_thread.h"
#include "gremlin_ui/src/main_thread_qt.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QMetaObject>
#include <QtCore/QThread>
#include <QtCore/QTimer>

#include <memory>
#include <utility>

bool gremlin_ui_is_main_thread()
{
    return QThread::isMainThread();
}

bool gremlin_ui_post_to_main(rust::Box<MainJob> job)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr) {
        return false;
    }
    // The functor is copied by Qt, the job may run once: share the one box. A call still
    // waiting when the application ends is dropped with it (the job is let go, not run).
    auto holder = std::make_shared<rust::Box<MainJob>>(std::move(job));
    QMetaObject::invokeMethod(
        app, [holder] { gremlin_ui_run_main_job(std::move(*holder)); }, Qt::QueuedConnection);
    return true;
}

bool gremlin_ui_next_turn(rust::Box<MainJob> job)
{
    auto* app = QCoreApplication::instance();
    if (app == nullptr) {
        return false;
    }
    // A zero-length single-shot timer (gremlin.notice.NoticeTimer): it runs at the event
    // loop's next turn, after the calls already posted, whatever is posted meanwhile.
    auto holder = std::make_shared<rust::Box<MainJob>>(std::move(job));
    QTimer::singleShot(0, app, [holder] { gremlin_ui_run_main_job(std::move(*holder)); });
    return true;
}
