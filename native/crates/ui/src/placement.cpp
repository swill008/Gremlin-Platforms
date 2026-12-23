// SPDX-License-Identifier: GPL-3.0-only
// The screens and windows `WindowPlacement` places (src/window_placement_model.rs).
#include "gremlin_ui_placement.h"

#include <QtCore/QObject>
#include <QtGui/QCursor>
#include <QtGui/QGuiApplication>
#include <QtGui/QScreen>
#include <QtGui/QWindow>

namespace {
QWindow* as_window(std::size_t address)
{
    return qobject_cast<QWindow*>(reinterpret_cast<QObject*>(address));
}

int32_t index_of(QScreen* screen)
{
    return screen == nullptr ? -1 : static_cast<int32_t>(QGuiApplication::screens().indexOf(screen));
}

QScreen* cursor_screen()
{
    if (QGuiApplication::instance() == nullptr) {
        return nullptr;
    }
    QScreen* screen = QGuiApplication::screenAt(QCursor::pos());
    return screen != nullptr ? screen : QGuiApplication::primaryScreen();
}
} // namespace

int32_t gremlin_ui_place_screen_count()
{
    return QGuiApplication::instance() == nullptr
               ? 0
               : static_cast<int32_t>(QGuiApplication::screens().size());
}

double gremlin_ui_place_screen_field(int32_t index, int32_t field)
{
    const auto screens = QGuiApplication::screens();
    if (index < 0 || index >= screens.size()) {
        return 0.0;
    }
    const QRect avail = screens.at(index)->availableGeometry();
    switch (field) {
    case 0: return avail.x();
    case 1: return avail.y();
    case 2: return avail.width();
    case 3: return avail.height();
    default: return screens.at(index)->devicePixelRatio();
    }
}

int32_t gremlin_ui_place_cursor_screen()
{
    return index_of(cursor_screen());
}

int32_t gremlin_ui_place_main_screen(std::size_t window)
{
    QWindow* main = window == 0 ? nullptr : as_window(window);
    QScreen* screen = main != nullptr ? main->screen() : nullptr;
    return index_of(screen != nullptr ? screen : cursor_screen());
}

bool gremlin_ui_place_window_ok(std::size_t window)
{
    return as_window(window) != nullptr;
}

int64_t gremlin_ui_place_window_get(std::size_t window, int32_t field)
{
    QWindow* w = as_window(window);
    if (w == nullptr) {
        return 0;
    }
    switch (field) {
    case 0: return w->minimumSize().width();
    case 1: return w->minimumSize().height();
    case 2: return w->frameMargins().left();
    case 3: return w->frameMargins().top();
    case 4: return w->frameMargins().right();
    case 5: return w->frameMargins().bottom();
    case 6: return w->isVisible() ? 1 : 0;
    case 7: return w->visibility() == QWindow::Maximized ? 1 : 0;
    case 8: return w->x();
    case 9: return w->y();
    case 10: return w->width();
    default: return w->height();
    }
}

double gremlin_ui_place_window_dpr(std::size_t window)
{
    QWindow* w = as_window(window);
    return w == nullptr ? 1.0 : w->devicePixelRatio();
}

void gremlin_ui_place_window_set(std::size_t window, int32_t op, int64_t a, int64_t b, int64_t c,
                                 int64_t d)
{
    QWindow* w = as_window(window);
    if (w == nullptr) {
        return;
    }
    switch (op) {
    case 0:
        w->setVisibility(a != 0 ? QWindow::Maximized : QWindow::Windowed);
        break;
    case 1:
        w->setWindowStates(a != 0 ? Qt::WindowMaximized : Qt::WindowNoState);
        break;
    case 2:
        w->setGeometry(QRect(static_cast<int>(a), static_cast<int>(b), static_cast<int>(c),
                             static_cast<int>(d)));
        break;
    case 3: w->setMinimumWidth(static_cast<int>(a)); break;
    case 4: w->setMinimumHeight(static_cast<int>(a)); break;
    case 5: w->setWidth(static_cast<int>(a)); break;
    // The start's one show of the main window (01 S79, S194), placed while hidden: 7 minimized,
    // keeping a maximized state for when it is restored; 8 in the state it was placed in.
    case 7:
        w->setWindowStates((w->windowStates() & Qt::WindowMaximized) | Qt::WindowMinimized);
        w->setVisible(true);
        break;
    case 8: w->setVisible(true); break;
    default: w->setHeight(static_cast<int>(a)); break;
    }
}
