// SPDX-License-Identifier: GPL-3.0-only
// The clipboard reads of the Device Mapping Editor: gremlin/ui/hardware_profile.py
// `clipboard_has_image`, `clipboard_pictures`, `_image_files`.
#include "gremlin_pictures_shim.h"

#include <QtCore/QFileInfo>
#include <QtCore/QList>
#include <QtCore/QMimeData>
#include <QtCore/QUrl>
#include <QtGui/QClipboard>
#include <QtGui/QGuiApplication>

namespace gremlin_pictures {

namespace {

// _clipboard: the application's clipboard, none without a QGuiApplication.
QClipboard* clipboard()
{
    return qobject_cast<QGuiApplication*>(QCoreApplication::instance()) != nullptr
               ? QGuiApplication::clipboard()
               : nullptr;
}

// pathlib's `Path.suffix`: from the last dot, none for a leading or trailing one.
QString suffix_of(const QString& local)
{
    int cut = static_cast<int>(local.lastIndexOf(QLatin1Char('/')));
    const int back = static_cast<int>(local.lastIndexOf(QLatin1Char('\\')));
    cut = cut > back ? cut : back;
    const QString name = local.mid(cut + 1);
    const int dot = static_cast<int>(name.lastIndexOf(QLatin1Char('.')));
    if (dot > 0 && dot + 1 < name.size())
        return name.mid(dot);
    return QString();
}

// _image_files: the local picture files among these URLs, in order (store.PICTURE_EXT).
QStringList image_files(const QList<QUrl>& urls)
{
    static const QStringList extensions = {QStringLiteral(".jpg"), QStringLiteral(".jpeg"),
                                           QStringLiteral(".png"), QStringLiteral(".webp"),
                                           QStringLiteral(".bmp")};
    QStringList out;
    for (const QUrl& url : urls) {
        if (!url.isLocalFile())
            continue;
        const QString local = url.toLocalFile();
        if (extensions.contains(suffix_of(local).toLower()) && QFileInfo(local).isFile())
            out.append(local);
    }
    return out;
}

// The test seams touch the clipboard only on the off-screen platform, whose clipboard lives in
// the process: on any other platform they would reach the user's real clipboard.
QClipboard* test_clipboard()
{
    return test_seam_allowed(rust::Str(QGuiApplication::platformName().toStdString())) ? clipboard()
                                                                                       : nullptr;
}

}  // namespace

bool test_seam_allowed(rust::Str platform)
{
    return text(platform) == QLatin1String("offscreen");
}

bool clipboard_has_image()
{
    QClipboard* board = clipboard();
    const QMimeData* data = board != nullptr ? board->mimeData() : nullptr;
    if (data == nullptr)
        return false;
    return data->hasImage() || !image_files(data->urls()).isEmpty();
}

bool clipboard_pictures(rust::Vec<rust::String>& files, QImage& image)
{
    files.clear();
    image = QImage();
    QClipboard* board = clipboard();
    const QMimeData* data = board != nullptr ? board->mimeData() : nullptr;
    if (data == nullptr)
        return false;
    const QStringList found = image_files(data->urls());
    if (!found.isEmpty()) {
        for (const QString& file : found)
            files.push_back(rust::String(file.toStdString()));
        return true;
    }
    image = board->image();
    return true;
}

void clipboard_clear_for_test()
{
    if (QClipboard* board = test_clipboard())
        board->clear();
}

void clipboard_set_image_for_test(const QImage& image)
{
    if (QClipboard* board = test_clipboard())
        board->setImage(image);
}

void clipboard_set_files_for_test(const rust::Vec<rust::String>& files)
{
    QClipboard* board = test_clipboard();
    if (board == nullptr)
        return;
    auto* data = new QMimeData;
    QList<QUrl> urls;
    for (const auto& file : files)
        urls.append(QUrl::fromLocalFile(QString::fromUtf8(file.data(), static_cast<qsizetype>(file.size()))));
    data->setUrls(urls);
    board->setMimeData(data);
}

}  // namespace gremlin_pictures
