// SPDX-License-Identifier: GPL-3.0-only
// Red debug mode's frame (gremlin/ui/debug_mode.py): its name, how a window's frame is found
// and the "hidden frames" guard. The installer that adds the frame is src/debug_frame.cpp.
#pragma once
#include <QtCore/QPointer>
#include <QtCore/QString>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

namespace gremlin_debug_frame {

// debug_mode.FRAME_NAME: the objectName of the frame every program window carries.
inline const char kFrameName[] = "gremlinDebugFrame";

// The window's frame, null when it has none (or no content item).
inline QQuickItem* frame_of(QQuickWindow* window)
{
    QQuickItem* root = window != nullptr ? window->contentItem() : nullptr;
    return root != nullptr ? root->findChild<QQuickItem*>(QString::fromLatin1(kFrameName))
                           : nullptr;
}

// debug_mode.hidden_frames: the window's frame has opacity 0 while this lives (a window grab,
// the eyedropper's sample) and gets its opacity back after.
class HiddenFrames {
public:
    explicit HiddenFrames(QQuickWindow* window) : m_frame(frame_of(window))
    {
        if (m_frame != nullptr) {
            m_before = m_frame->opacity();
            m_frame->setOpacity(0.0);
        }
    }
    ~HiddenFrames()
    {
        if (!m_frame.isNull())
            m_frame->setOpacity(m_before);
    }
    HiddenFrames(const HiddenFrames&) = delete;
    HiddenFrames& operator=(const HiddenFrames&) = delete;

private:
    QPointer<QQuickItem> m_frame;
    double m_before = 1.0;
};

}  // namespace gremlin_debug_frame
