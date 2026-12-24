// SPDX-License-Identifier: GPL-3.0-only
// The system tray's Win32 and Qt parts (see include/gremlin_ui_system_tray.h).
#include "gremlin_ui_system_tray.h"
#include "gremlin_ui/src/system_tray.cxxqt.h"

#include <QtCore/QAbstractNativeEventFilter>
#include <QtCore/QCoreApplication>
#include <QtCore/QEvent>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtGui/QCloseEvent>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>

#include <map>
#include <mutex>
#include <utility>

#ifdef Q_OS_WIN
#include <windows.h>
#include <shellapi.h>
#pragma comment(lib, "user32.lib")
#pragma comment(lib, "shell32.lib")
#endif

namespace {

QObject* as_object(uint64_t address)
{
    return reinterpret_cast<QObject*>(static_cast<uintptr_t>(address));
}

uint64_t address_of(const void* object)
{
    return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(object));
}

// Shell_NotifyIcon and window values (shellapi.h, winuser.h), kept here so the recorded
// calls read the same off Windows.
constexpr uint32_t kNimAdd = 0;
constexpr uint32_t kNimModify = 1;
constexpr uint32_t kNimDelete = 2;
constexpr uint32_t kNimSetVersion = 4;
constexpr uint32_t kNifMessage = 0x01;
constexpr uint32_t kNifIcon = 0x02;
constexpr uint32_t kNifTip = 0x04;
constexpr uint32_t kNifInfo = 0x10;
constexpr uint32_t kNifShowTip = 0x80;
constexpr uint32_t kNiifInfo = 0x01;
constexpr uint32_t kBalloonMs = 10000;
constexpr uint32_t kTpmLeftAlignRightButton = 0x0000 | 0x0002;
constexpr uint32_t kWmNull = 0;
constexpr uint32_t kWmDestroy = 0x0002;

class TrayGlue;
std::map<const SystemTray*, TrayGlue*> g_glues;

// Tests: knobs for the next tray made (gremlin_ui_st_poke on tray 0), used once.
struct Knobs {
    uint64_t display = 1;
    uint32_t last_error = 0;
    uint32_t fail_create = 0;
    uint32_t fail_add = 0;
};
Knobs g_next;

// GUID_CONSOLE_DISPLAY_STATE {6fe69556-704a-47a0-8f24-c28d936fda47}.
#ifdef Q_OS_WIN
const GUID kConsoleDisplayState = {0x6fe69556, 0x704a, 0x47a0,
                                   {0x8f, 0x24, 0xc2, 0x8d, 0x93, 0x6f, 0xda, 0x47}};
LRESULT CALLBACK tray_proc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam);
#endif

// The C++ half of one SystemTray: its Win32 resources (or their record), the main window's
// event filter and the application's native filter.
class TrayGlue : public QObject, public QAbstractNativeEventFilter {
public:
    TrayGlue(SystemTray* tray, QWindow* window, bool native)
        : QObject(tray), m_tray(tray), m_window(window), m_native(native)
    {
        m_knob_display = g_next.display;
        m_knob_last_error = g_next.last_error;
        m_knob_fail_create = g_next.fail_create;
        m_knob_fail_add = g_next.fail_add;
        g_next = Knobs();
    }

    ~TrayGlue() override
    {
        remove_native_filter();
        restore_auto_quit();
#ifdef Q_OS_WIN
        if (m_native && m_hwnd != 0) {
            // The window outlives its tray object only if nobody released it: it must not
            // reach this glue any more.
            SetWindowLongPtrW(reinterpret_cast<HWND>(m_hwnd), GWLP_USERDATA, 0);
        }
#endif
        g_glues.erase(m_tray);
    }

    SystemTray* m_tray;
    QPointer<QWindow> m_window;
    bool m_native;
    // The tray window (a fake handle when not native), its class, the icons.
    uint64_t m_hwnd = 0;
    uint16_t m_atom = 0;
    uint64_t m_instance = 0;
    uint64_t m_idle = 0;
    uint64_t m_active = 0;
    uint64_t m_display = 0;
    uint32_t m_taskbar_created = 0;
    uint32_t m_quit_request = 0;
    uint32_t m_last_error = 0;
    uint64_t m_main_hwnd = 0;
    bool m_filter_installed = false;
    // Qt's automatic quit as it was before the tray turned it off (restored at release).
    bool m_auto_quit_off = false;
    bool m_quit_on_last_window = true;
    bool m_quit_lock = true;
    // The recorded calls: Qt's thread writes them, any thread reads them (the control API's
    // tray.state), so only under m_calls_lock.
    std::mutex m_calls_lock;
    QJsonArray m_calls;
    // Test knobs.
    int64_t m_knob_main_hwnd = -1;
    int64_t m_knob_native_state = -2;
    uint64_t m_knob_display = 1;
    uint32_t m_knob_last_error = 0;
    uint32_t m_knob_fail_create = 0;
    uint32_t m_knob_fail_add = 0;

    void record(QJsonObject call)
    {
        const std::lock_guard<std::mutex> hold(m_calls_lock);
        m_calls.append(call);
    }

    QString calls_text()
    {
        const std::lock_guard<std::mutex> hold(m_calls_lock);
        return QString::fromUtf8(QJsonDocument(m_calls).toJson(QJsonDocument::Compact));
    }

    void clear_calls()
    {
        const std::lock_guard<std::mutex> hold(m_calls_lock);
        m_calls = QJsonArray();
    }

    // Python: the X (a spontaneous close) hides when the option is on and there is an icon;
    // the event is ignored before the hide.
    bool close_event(QEvent* event, bool spontaneous)
    {
        if (!m_tray->_closeHides(spontaneous)) {
            return false;
        }
        event->ignore();
        m_tray->_closeHide();
        return true;
    }

    bool eventFilter(QObject* watched, QEvent* event) override
    {
        if (event->type() == QEvent::Close && close_event(event, event->spontaneous())) {
            return true;
        }
        if (event->type() == QEvent::Expose) {
            m_tray->_expose();
        }
        return QObject::eventFilter(watched, event);
    }

    // Python NativeShowFilter: sees every message of the process; checks the window handle
    // first and only queues the follow-up. Never takes a message.
    bool nativeEventFilter(const QByteArray& /*event_type*/, void* message,
                           qintptr* /*result*/) override
    {
#ifdef Q_OS_WIN
        const uint64_t hwnd = m_main_hwnd;
        const uint64_t address = address_of(message);
        if (hwnd == 0 || address == 0) {
            return false;
        }
        const auto* msg = static_cast<const MSG*>(message);
        const uint64_t msg_hwnd = address_of(msg->hwnd);
        if (msg_hwnd != hwnd) {
            return false;
        }
        const auto lparam = static_cast<int64_t>(msg->lParam);
        uint32_t flags = 0;
        if (gremlin_ui_st_reads_pos(msg->message, lparam)) {
            flags = reinterpret_cast<const WINDOWPOS*>(msg->lParam)->flags;
        }
        if (gremlin_ui_st_filter_rule(hwnd, address, msg_hwnd, msg->message,
                                      static_cast<uint64_t>(msg->wParam), lparam, flags)
            == 2) {
            m_tray->_nativeShown();
        }
#else
        Q_UNUSED(message);
#endif
        return false;
    }

    // A window hidden to the tray leaves no visible window, and Qt then quits by itself as
    // soon as another window closes (quitOnLastWindowClosed) or any QEventLoopLocker lets
    // go (quitLockEnabled): the X or a minimize quit the program instead of hiding it
    // (01 S85). With the tray the program quits only when asked (File > Exit, the tray's
    // Exit, the X with Minimize to tray off: Main.qml's Qt.quit()).
    void turn_off_auto_quit()
    {
        if (m_auto_quit_off) {
            return;
        }
        m_quit_on_last_window = QGuiApplication::quitOnLastWindowClosed();
        m_quit_lock = QCoreApplication::isQuitLockEnabled();
        QGuiApplication::setQuitOnLastWindowClosed(false);
        QCoreApplication::setQuitLockEnabled(false);
        m_auto_quit_off = true;
    }

    void restore_auto_quit()
    {
        if (!m_auto_quit_off) {
            return;
        }
        QGuiApplication::setQuitOnLastWindowClosed(m_quit_on_last_window);
        QCoreApplication::setQuitLockEnabled(m_quit_lock);
        m_auto_quit_off = false;
    }

    void remove_native_filter()
    {
        if (m_filter_installed) {
            if (auto* app = QCoreApplication::instance()) {
                app->removeNativeEventFilter(this);
            }
            m_filter_installed = false;
        }
    }

    // A message to the tray window (Windows' or a test's).
    int64_t dispatch(uint32_t message, uint64_t wparam, int64_t lparam, bool& handled)
    {
        handled = false;
        if (m_hwnd == 0 || !gremlin_ui_st_handles(message, m_taskbar_created, m_quit_request)) {
            return 0;
        }
        handled = true;
        int32_t display = -1;
#ifdef Q_OS_WIN
        if (message == WM_POWERBROADCAST && wparam == PBT_POWERSETTINGCHANGE && lparam != 0) {
            const auto* setting = reinterpret_cast<const POWERBROADCAST_SETTING*>(lparam);
            if (IsEqualGUID(setting->PowerSetting, kConsoleDisplayState)) {
                display = setting->Data[0];
            }
        }
#endif
        return m_tray->_message(message, wparam, lparam, display);
    }

    QString notify(uint32_t op, uint32_t flags, bool active, const QString& tip,
                   const QString& text, const QString& title, uint32_t timeout_or_version,
                   uint32_t info_flags)
    {
        const uint64_t icon = active ? m_active : m_idle;
        if (!m_native) {
            static const char* const names[] = {"add", "modify", "delete", "", "version"};
            QJsonObject call{{"call", "notify"},
                             {"op", QString::fromLatin1(names[op])},
                             {"hwnd", qint64(m_hwnd)},
                             {"flags", qint64(flags)}};
            if (op == kNimAdd || op == kNimModify) {
                call["icon"] = active ? "active" : "idle";
                call["message"] = qint64(gremlin_ui_st_wm_tray());
            }
            if (!tip.isEmpty()) {
                call["tip"] = tip;
            }
            if (flags & kNifInfo) {
                call["title"] = title;
                call["text"] = text;
                call["timeout"] = qint64(timeout_or_version);
                call["info_flags"] = qint64(info_flags);
            }
            if (op == kNimSetVersion) {
                call["version"] = qint64(timeout_or_version);
            }
            record(call);
            if (op == kNimAdd && m_knob_fail_add != 0) {
                // Refused once (Explorer not ready); the next add takes.
                return QStringLiteral("Shell_NotifyIcon\t%1").arg(std::exchange(m_knob_fail_add, 0u));
            }
            return {};
        }
#ifdef Q_OS_WIN
        NOTIFYICONDATAW data{};
        data.cbSize = sizeof(data);
        data.hWnd = reinterpret_cast<HWND>(m_hwnd);
        data.uID = 0;
        data.uFlags = flags;
        data.uCallbackMessage = op == kNimDelete || op == kNimSetVersion ? 0 : gremlin_ui_st_wm_tray();
        data.hIcon = op == kNimDelete || op == kNimSetVersion ? nullptr
                                                              : reinterpret_cast<HICON>(icon);
        wcsncpy_s(data.szTip, reinterpret_cast<const wchar_t*>(tip.utf16()), _TRUNCATE);
        wcsncpy_s(data.szInfo, reinterpret_cast<const wchar_t*>(text.utf16()), _TRUNCATE);
        data.uTimeout = timeout_or_version;
        wcsncpy_s(data.szInfoTitle, reinterpret_cast<const wchar_t*>(title.utf16()), _TRUNCATE);
        data.dwInfoFlags = info_flags;
        if (!Shell_NotifyIconW(op, &data)) {
            return QStringLiteral("Shell_NotifyIcon\t%1").arg(GetLastError());
        }
#else
        Q_UNUSED(icon);
#endif
        return {};
    }
};

TrayGlue* glue_of(uint64_t glue)
{
    return reinterpret_cast<TrayGlue*>(static_cast<uintptr_t>(glue));
}

TrayGlue* tray_glue(uint64_t tray)
{
    const auto* key = reinterpret_cast<const SystemTray*>(static_cast<uintptr_t>(tray));
    const auto found = g_glues.find(key);
    return found == g_glues.end() ? nullptr : found->second;
}

#ifdef Q_OS_WIN
LRESULT CALLBACK tray_proc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam)
{
    if (message == WM_NCCREATE) {
        const auto* create = reinterpret_cast<const CREATESTRUCTW*>(lparam);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA,
                          reinterpret_cast<LONG_PTR>(create->lpCreateParams));
    }
    auto* glue = reinterpret_cast<TrayGlue*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    if (glue != nullptr && glue->m_hwnd == address_of(hwnd)) {
        bool handled = false;
        const int64_t result = glue->dispatch(message, static_cast<uint64_t>(wparam),
                                              static_cast<int64_t>(lparam), handled);
        if (handled) {
            return static_cast<LRESULT>(result);
        }
    }
    return DefWindowProcW(hwnd, message, wparam, lparam);
}

QString win_error(const char* function)
{
    return QStringLiteral("%1\t%2").arg(QString::fromLatin1(function)).arg(GetLastError());
}
#endif

} // namespace

uint64_t gremlin_ui_st_new(uint64_t window, bool native)
{
    auto* tray = new SystemTray();
    auto* glue = new TrayGlue(tray, qobject_cast<QWindow*>(as_object(window)), native);
    g_glues[tray] = glue;
    tray->_init(address_of(glue), address_of(tray));
    return address_of(tray);
}

bool gremlin_ui_st_alive(uint64_t tray)
{
    return tray_glue(tray) != nullptr;
}

QString gremlin_ui_st_create(uint64_t glue_address, const QString& idle_icon,
                             const QString& active_icon)
{
    TrayGlue* glue = glue_of(glue_address);
    if (!glue->m_native) {
        glue->record(QJsonObject{{"call", "create"}, {"idle", idle_icon}, {"active", active_icon}});
        if (glue->m_knob_fail_create != 0) {
            return QStringLiteral("CreateWindowEx\t%1").arg(glue->m_knob_fail_create);
        }
        glue->m_idle = 101;
        glue->m_active = 202;
        glue->m_taskbar_created = 49999;
        glue->m_quit_request = 49998;
        glue->m_atom = 7;
        glue->m_instance = 3;
        glue->m_hwnd = 55;
        return {};
    }
#ifdef Q_OS_WIN
    const int size = GetSystemMetrics(SM_CXSMICON);
    for (auto [path, slot] : {std::pair{&idle_icon, &glue->m_idle},
                              std::pair{&active_icon, &glue->m_active}}) {
        HANDLE icon = LoadImageW(nullptr, reinterpret_cast<const wchar_t*>(path->utf16()),
                                 IMAGE_ICON, size, size, LR_LOADFROMFILE);
        if (icon == nullptr) {
            return win_error("LoadImage");
        }
        *slot = address_of(icon);
    }
    glue->m_taskbar_created = RegisterWindowMessageW(L"TaskbarCreated");
    if (glue->m_taskbar_created == 0) {
        return win_error("RegisterWindowMessage");
    }
    glue->m_quit_request = RegisterWindowMessageW(L"GremlinPlatformsQuitRequest");
    if (glue->m_quit_request == 0) {
        return win_error("RegisterWindowMessage");
    }
    HINSTANCE instance = GetModuleHandleW(nullptr);
    if (instance == nullptr) {
        return win_error("GetModuleHandle");
    }
    glue->m_instance = address_of(instance);
    WNDCLASSW wc{};
    wc.hInstance = instance;
    wc.lpszClassName = L"JoystickGremlinSystemTray";
    wc.lpfnWndProc = tray_proc;
    const ATOM atom = RegisterClassW(&wc);
    if (atom == 0) {
        return win_error("RegisterClass");
    }
    glue->m_atom = atom;
    HWND hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, reinterpret_cast<LPCWSTR>(static_cast<ULONG_PTR>(atom)),
                                L"Gremlin-Platforms", WS_OVERLAPPED, 0, 0, 0, 0, nullptr,
                                nullptr, instance, glue);
    if (hwnd == nullptr) {
        return win_error("CreateWindowEx");
    }
    glue->m_hwnd = address_of(hwnd);
#endif
    return {};
}

uint64_t gremlin_ui_st_register_display(uint64_t glue_address)
{
    TrayGlue* glue = glue_of(glue_address);
    if (!glue->m_native) {
        glue->record(QJsonObject{{"call", "register_display"}});
        glue->m_last_error = glue->m_knob_last_error;
        glue->m_display = glue->m_knob_display;
        return glue->m_display;
    }
#ifdef Q_OS_WIN
    HPOWERNOTIFY handle = RegisterPowerSettingNotification(
        reinterpret_cast<HWND>(glue->m_hwnd), &kConsoleDisplayState, DEVICE_NOTIFY_WINDOW_HANDLE);
    glue->m_last_error = GetLastError();
    glue->m_display = address_of(handle);
#endif
    return glue->m_display;
}

uint32_t gremlin_ui_st_last_error(uint64_t glue)
{
    return glue_of(glue)->m_last_error;
}

void gremlin_ui_st_unregister_display(uint64_t glue_address)
{
    TrayGlue* glue = glue_of(glue_address);
    if (glue->m_display == 0) {
        return;
    }
    if (!glue->m_native) {
        glue->record(QJsonObject{{"call", "unregister_display"}});
    }
#ifdef Q_OS_WIN
    else {
        UnregisterPowerSettingNotification(
            reinterpret_cast<HPOWERNOTIFY>(static_cast<uintptr_t>(glue->m_display)));
    }
#endif
    glue->m_display = 0;
}

QString gremlin_ui_st_add_icon(uint64_t glue_address, bool active)
{
    TrayGlue* glue = glue_of(glue_address);
    const QString added = glue->notify(kNimAdd, kNifIcon | kNifMessage | kNifTip | kNifShowTip,
                                       active, QStringLiteral("Gremlin-Platforms"), {}, {}, 0, 0);
    if (!added.isEmpty()) {
        return added;
    }
    return glue->notify(kNimSetVersion, 0, false, {}, {}, {}, gremlin_ui_st_icon_version(), 0);
}

void gremlin_ui_st_set_icon(uint64_t glue, bool active)
{
    glue_of(glue)->notify(kNimModify, kNifIcon, active, {}, {}, {}, 0, 0);
}

void gremlin_ui_st_balloon(uint64_t glue, bool active, const QString& title, const QString& text)
{
    glue_of(glue)->notify(kNimModify, kNifInfo, active, QStringLiteral("Gremlin-Platforms"), text,
                          title, kBalloonMs, kNiifInfo);
}

void gremlin_ui_st_delete_icon(uint64_t glue)
{
    glue_of(glue)->notify(kNimDelete, 0, false, {}, {}, {}, 0, 0);
}

void gremlin_ui_st_show_menu(uint64_t glue_address, const QString& items, int32_t x, int32_t y)
{
    TrayGlue* glue = glue_of(glue_address);
    const QJsonArray entries = QJsonDocument::fromJson(items.toUtf8()).array();
    if (!glue->m_native) {
        glue->record(QJsonObject{{"call", "menu"},
                                 {"items", entries},
                                 {"x", x},
                                 {"y", y},
                                 {"flags", qint64(kTpmLeftAlignRightButton)},
                                 {"foreground", qint64(glue->m_hwnd)},
                                 {"post", qint64(kWmNull)}});
        return;
    }
#ifdef Q_OS_WIN
    HMENU menu = CreatePopupMenu();
    for (const auto& value : entries) {
        const QJsonArray entry = value.toArray();
        const QString text = entry.at(2).toString();
        AppendMenuW(menu, static_cast<UINT>(entry.at(0).toInteger()),
                    static_cast<UINT_PTR>(entry.at(1).toInteger()),
                    reinterpret_cast<const wchar_t*>(text.utf16()));
    }
    HWND hwnd = reinterpret_cast<HWND>(glue->m_hwnd);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(menu, kTpmLeftAlignRightButton, x, y, 0, hwnd, nullptr);
    PostMessageW(hwnd, kWmNull, 0, 0);
    DestroyMenu(menu);
#else
    Q_UNUSED(x);
    Q_UNUSED(y);
#endif
}

uint32_t gremlin_ui_st_taskbar_created(uint64_t glue)
{
    return glue_of(glue)->m_taskbar_created;
}

uint32_t gremlin_ui_st_quit_request(uint64_t glue)
{
    return glue_of(glue)->m_quit_request;
}

void gremlin_ui_st_watch_visibility(uint64_t glue_address)
{
    TrayGlue* glue = glue_of(glue_address);
    if (glue->m_window.isNull()) {
        return;
    }
    SystemTray* tray = glue->m_tray;
    QObject::connect(glue->m_window.data(), &QWindow::visibilityChanged, glue,
                     [tray](QWindow::Visibility mode) { tray->_visibility(int32_t(mode)); });
}

void gremlin_ui_st_install_filters(uint64_t glue_address)
{
    TrayGlue* glue = glue_of(glue_address);
    if (!glue->m_window.isNull()) {
        glue->m_window->installEventFilter(glue);
    }
    auto* app = QCoreApplication::instance();
    if (app == nullptr) {
        return;
    }
    glue->turn_off_auto_quit();
    gremlin_ui_st_refresh_main_hwnd(glue_address);
    app->installNativeEventFilter(glue);
    glue->m_filter_installed = true;
}

int32_t gremlin_ui_st_visibility(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    return window == nullptr ? -1 : int32_t(window->visibility());
}

int32_t gremlin_ui_st_is_visible(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    return window == nullptr ? -1 : (window->isVisible() ? 1 : 0);
}

int32_t gremlin_ui_st_placed_maximized(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    if (window == nullptr) {
        return -1;
    }
    return window->windowStates().testFlag(Qt::WindowMaximized) ? 1 : 0;
}

bool gremlin_ui_st_set_visibility(uint64_t glue, int32_t mode)
{
    QWindow* window = glue_of(glue)->m_window.data();
    if (window == nullptr) {
        return false;
    }
    window->setVisibility(QWindow::Visibility(mode));
    return true;
}

bool gremlin_ui_st_hide(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    if (window == nullptr) {
        return false;
    }
    window->hide();
    return true;
}

bool gremlin_ui_st_raise(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    if (window == nullptr) {
        return false;
    }
    window->raise();
    return true;
}

bool gremlin_ui_st_request_activate(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    if (window == nullptr) {
        return false;
    }
    window->requestActivate();
    return true;
}

uint64_t gremlin_ui_st_refresh_main_hwnd(uint64_t glue_address)
{
    TrayGlue* glue = glue_of(glue_address);
    uint64_t hwnd = 0;
    if (glue->m_knob_main_hwnd >= 0) {
        hwnd = uint64_t(glue->m_knob_main_hwnd);
    } else if (QGuiApplication::platformName() == QLatin1String("windows")
               && !glue->m_window.isNull()) {
        hwnd = uint64_t(glue->m_window->winId());
    }
    glue->m_main_hwnd = hwnd;
    return hwnd;
}

int32_t gremlin_ui_st_native_state(uint64_t glue_address, uint64_t hwnd)
{
    TrayGlue* glue = glue_of(glue_address);
    if (glue->m_knob_native_state > -2) {
        return int32_t(glue->m_knob_native_state);
    }
#ifdef Q_OS_WIN
    if (hwnd != 0) {
        HWND handle = reinterpret_cast<HWND>(static_cast<uintptr_t>(hwnd));
        return (IsWindowVisible(handle) ? 1 : 0) | (IsIconic(handle) ? 2 : 0);
    }
#else
    Q_UNUSED(hwnd);
#endif
    return -1;
}

int32_t gremlin_ui_st_invoke_toggle_run(uint64_t glue)
{
    QWindow* window = glue_of(glue)->m_window.data();
    if (window == nullptr) {
        return -1;
    }
    return QMetaObject::invokeMethod(window, "toggleRun") ? 1 : 0;
}

void gremlin_ui_st_later(uint64_t glue, int32_t which, const QString& arg)
{
    SystemTray* tray = glue_of(glue)->m_tray;
    QTimer::singleShot(0, tray, [tray, which, arg]() { tray->_later(which, arg); });
}

void gremlin_ui_st_release(uint64_t tray)
{
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return;
    }
    glue->remove_native_filter();
    glue->restore_auto_quit();
    const uint64_t glue_address = address_of(glue);
    gremlin_ui_st_unregister_display(glue_address);
    if (glue->m_hwnd != 0) {
        if (!glue->m_native) {
            glue->record(QJsonObject{{"call", "destroy_window"}});
            bool handled = false;
            glue->dispatch(kWmDestroy, 0, 0, handled);
        }
#ifdef Q_OS_WIN
        else {
            DestroyWindow(reinterpret_cast<HWND>(static_cast<uintptr_t>(glue->m_hwnd)));
        }
#endif
        glue->m_hwnd = 0;
    }
    if (glue->m_atom != 0) {
        if (!glue->m_native) {
            glue->record(QJsonObject{{"call", "unregister_class"}});
        }
#ifdef Q_OS_WIN
        else {
            UnregisterClassW(reinterpret_cast<LPCWSTR>(static_cast<ULONG_PTR>(glue->m_atom)),
                             reinterpret_cast<HINSTANCE>(static_cast<uintptr_t>(glue->m_instance)));
        }
#endif
        glue->m_atom = 0;
    }
    for (uint64_t* icon : {&glue->m_idle, &glue->m_active}) {
        if (*icon != 0) {
            if (!glue->m_native) {
                glue->record(QJsonObject{{"call", "destroy_icon"}, {"icon", qint64(*icon)}});
            }
#ifdef Q_OS_WIN
            else {
                DestroyIcon(reinterpret_cast<HICON>(static_cast<uintptr_t>(*icon)));
            }
#endif
        }
        *icon = 0;
    }
}

int64_t gremlin_ui_st_dispatch(uint64_t tray, uint32_t message, uint64_t wparam, int64_t lparam,
                               bool& handled)
{
    handled = false;
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return 0;
    }
#ifdef Q_OS_WIN
    if (glue->m_native && glue->m_hwnd != 0) {
        // The real window procedure, as Windows would call it.
        const LRESULT result = SendMessageW(reinterpret_cast<HWND>(glue->m_hwnd), message,
                                            static_cast<WPARAM>(wparam),
                                            static_cast<LPARAM>(lparam));
        handled = gremlin_ui_st_handles(message, glue->m_taskbar_created, glue->m_quit_request);
        return static_cast<int64_t>(result);
    }
#endif
    return glue->dispatch(message, wparam, lparam, handled);
}

bool gremlin_ui_st_filter(uint64_t tray, uint64_t hwnd, uint32_t message, uint64_t wparam,
                          int64_t pos_flags)
{
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return false;
    }
#ifdef Q_OS_WIN
    WINDOWPOS pos{};
    pos.flags = pos_flags >= 0 ? UINT(pos_flags) : 0;
    MSG msg{};
    msg.hwnd = reinterpret_cast<HWND>(static_cast<uintptr_t>(hwnd));
    msg.message = message;
    msg.wParam = static_cast<WPARAM>(wparam);
    msg.lParam = pos_flags >= 0 ? reinterpret_cast<LPARAM>(&pos) : 0;
    qintptr result = 0;
    return glue->nativeEventFilter(QByteArrayLiteral("windows_generic_MSG"), &msg, &result);
#else
    Q_UNUSED(hwnd);
    Q_UNUSED(message);
    Q_UNUSED(wparam);
    Q_UNUSED(pos_flags);
    return false;
#endif
}

void gremlin_ui_st_activity(uint64_t tray)
{
    if (TrayGlue* glue = tray_glue(tray)) {
        glue->m_tray->_activityChanged();
    }
}

bool gremlin_ui_st_close_event(uint64_t tray, bool spontaneous)
{
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return false;
    }
    QCloseEvent event;
    return glue->close_event(&event, spontaneous) && !event.isAccepted();
}

void gremlin_ui_st_restore(uint64_t tray, const QString& cause)
{
    if (TrayGlue* glue = tray_glue(tray)) {
        glue->m_tray->_restore(cause);
    }
}

void gremlin_ui_st_show_balloon(uint64_t tray, const QString& title, const QString& text)
{
    if (TrayGlue* glue = tray_glue(tray)) {
        glue->m_tray->_showBalloon(title, text);
    }
}

void gremlin_ui_st_set_tip(uint64_t tray, const QString& tip)
{
    if (TrayGlue* glue = tray_glue(tray)) {
        // NIM_MODIFY with NIF_TIP only: the icon stays as it is.
        glue->notify(kNimModify, kNifTip, false, tip, {}, {}, 0, 0);
    }
}

int64_t gremlin_ui_st_get(uint64_t tray, const QString& key)
{
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return -1;
    }
    if (key == QLatin1String("main_hwnd")) {
        return int64_t(glue->m_main_hwnd);
    }
    if (key == QLatin1String("hwnd")) {
        return int64_t(glue->m_hwnd);
    }
    if (key == QLatin1String("display")) {
        return int64_t(glue->m_display);
    }
    if (key == QLatin1String("quit_request")) {
        return int64_t(glue->m_quit_request);
    }
    if (key == QLatin1String("taskbar_created")) {
        return int64_t(glue->m_taskbar_created);
    }
    if (key == QLatin1String("filter_installed")) {
        return glue->m_filter_installed ? 1 : 0;
    }
    if (key == QLatin1String("auto_quit")) {
        // 1 while Qt would still quit by itself (another window closing, a loop locker).
        return QGuiApplication::quitOnLastWindowClosed() || QCoreApplication::isQuitLockEnabled()
                   ? 1
                   : 0;
    }
    return glue->m_tray->_get(key);
}

QString gremlin_ui_st_calls(uint64_t tray)
{
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return QStringLiteral("[]");
    }
    return glue->calls_text();
}

void gremlin_ui_st_poke(uint64_t tray, const QString& key, int64_t value)
{
    if (tray == 0) {
        if (key == QLatin1String("display_handle")) {
            g_next.display = uint64_t(value);
        } else if (key == QLatin1String("last_error")) {
            g_next.last_error = uint32_t(value);
        } else if (key == QLatin1String("fail_create")) {
            g_next.fail_create = uint32_t(value);
        } else if (key == QLatin1String("fail_add")) {
            g_next.fail_add = uint32_t(value);
        }
        return;
    }
    TrayGlue* glue = tray_glue(tray);
    if (glue == nullptr) {
        return;
    }
    if (key == QLatin1String("main_hwnd")) {
        glue->m_knob_main_hwnd = value;
        glue->m_main_hwnd = value >= 0 ? uint64_t(value) : 0;
    } else if (key == QLatin1String("native_state")) {
        glue->m_knob_native_state = value;
    } else if (key == QLatin1String("display_handle")) {
        glue->m_knob_display = uint64_t(value);
    } else if (key == QLatin1String("last_error")) {
        glue->m_knob_last_error = uint32_t(value);
    } else if (key == QLatin1String("fail_create")) {
        glue->m_knob_fail_create = uint32_t(value);
    } else if (key == QLatin1String("fail_add")) {
        glue->m_knob_fail_add = uint32_t(value);
    } else if (key == QLatin1String("clear_calls")) {
        glue->clear_calls();
    } else {
        glue->m_tray->_poke(key, value);
    }
}
