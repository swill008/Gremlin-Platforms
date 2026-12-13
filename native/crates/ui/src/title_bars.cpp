// SPDX-License-Identifier: GPL-3.0-only
// Title bars (01 S57; see include/gremlin_ui_title_bars.h): built with `qt_base`, so the Rust
// program starts them too, not only the Python-hosted build.
#include "gremlin_ui_title_bars.h"
#include "gremlin_ui/src/title_bars.cxxqt.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QObject>
#include <QtCore/QSet>
#include <QtGui/QWindow>

#include <utility>

#ifdef Q_OS_WIN
#include <windows.h>
#endif

namespace {

QObject* as_object(uint64_t address)
{
    return reinterpret_cast<QObject*>(static_cast<uintptr_t>(address));
}

// Watches every window's title and writes the title bar's text (window_titles.TitleBars).
class TitleBars : public QObject {
public:
    TitleBars(QObject* app, QString program, bool native)
        : QObject(app), m_program(std::move(program)), m_native(native)
    {
    }

    // A Show event of a QWindow watches it; the event always goes on.
    bool eventFilter(QObject* obj, QEvent* event) override
    {
        if (event->type() == QEvent::Show) {
            if (auto* window = qobject_cast<QWindow*>(obj)) {
                watch(window);
            }
        }
        return false;
    }

    void watch(QWindow* window)
    {
        if (!m_seen.contains(window)) {
            m_seen.insert(window);
            QObject::connect(window, &QWindow::windowTitleChanged, this,
                             [this, window](const QString&) { apply(window); });
            QObject::connect(window, &QObject::destroyed, this,
                             [this, window](QObject*) { m_seen.remove(window); });
        }
        apply(window);
    }

    void apply(QWindow* window)
    {
        const QString text = gremlin_ui_wp_format_title(window->title(), m_program);
        m_last = text;
        if (!m_native) {
            return;
        }
#ifdef Q_OS_WIN
        // int(window.winId()) makes the native window; SetWindowTextW when the handle is
        // not 0; its result is not looked at.
        const auto hwnd = reinterpret_cast<HWND>(window->winId());
        if (hwnd != nullptr) {
            SetWindowTextW(hwnd, reinterpret_cast<LPCWSTR>(text.utf16()));
        }
#endif
    }

    QString last() const { return m_last; }

private:
    QString m_program;
    bool m_native;
    QSet<QWindow*> m_seen;
    QString m_last;
};

} // namespace

uint64_t gremlin_ui_title_bars_new(uint64_t app, const QString& program, bool native,
                                   bool watch_shown)
{
    // 0 is the running application.
    QObject* owner = app != 0 ? as_object(app) : QCoreApplication::instance();
    auto* bars = new TitleBars(owner, program, native);
    if (watch_shown && owner != nullptr) {
        owner->installEventFilter(bars);
    }
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(static_cast<QObject*>(bars)));
}

void gremlin_ui_title_bars_watch(uint64_t bars, uint64_t window)
{
    auto* self = dynamic_cast<TitleBars*>(as_object(bars));
    auto* win = qobject_cast<QWindow*>(as_object(window));
    if (self != nullptr && win != nullptr) {
        self->watch(win);
    }
}

QString gremlin_ui_title_bars_last(uint64_t bars)
{
    auto* self = dynamic_cast<TitleBars*>(as_object(bars));
    return self != nullptr ? self->last() : QString();
}
