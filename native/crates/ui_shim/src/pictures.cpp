// SPDX-License-Identifier: GPL-3.0-only
// The Device Mapping Editor's picture work: gremlin/ui/hardware_profile.py (exact_page,
// save_area, _save_image, adjust_photo, png_bytes, color_at's pixel step), gremlin/ui/device_photo.py
// (matte, _with_key) and gremlin/ui/util.py (page_layout, paint_fitted, save_images_as_pdf).
#include "gremlin_pictures_shim.h"

#include <QtCore/QBuffer>
#include <QtCore/QByteArray>
#include <QtCore/QIODevice>
#include <QtCore/QMarginsF>
#include <QtCore/QRect>
#include <QtCore/QRectF>
#include <QtCore/QSizeF>
#include <QtGui/QColor>
#include <QtGui/QImageReader>
#include <QtGui/QPageSize>
#include <QtGui/QPdfWriter>
#include <algorithm>
#include <cmath>
#include <cstring>

namespace gremlin_pictures {

namespace {

// hardware_profile.PDF_PPI: a PDF without a paper is the picture at 96 pixels an inch.
constexpr double kPdfPpi = 96.0;

// The key of the background in a device photo's text chunk (store.DEVICE_PHOTO_KEY).
const char kDevicePhotoKey[] = "GremlinBackgroundKey";

rust::Vec<std::uint8_t> to_vec(const QByteArray& data)
{
    rust::Vec<std::uint8_t> out;
    out.reserve(static_cast<std::size_t>(data.size()));
    for (char c : data)
        out.push_back(static_cast<std::uint8_t>(c));
    return out;
}

// util.save_images_as_pdf for one picture: one page, on the paper of `layout` (inside its
// margins, as large as fits, centred) or, with none, a page of the picture's own shape.
bool save_pdf(const QImage& image, const QString& path, double scale, const QPageLayout* layout)
{
    if (image.isNull() || path.isEmpty())
        return false;
    const double factor = std::max(1.0, scale);
    QPdfWriter writer(path);
    writer.setResolution(96);
    if (layout != nullptr) {
        writer.setPageLayout(*layout);
    } else {
        writer.setPageMargins(QMarginsF(0, 0, 0, 0));
        writer.setPageSize(QPageSize(QSizeF(image.width() / factor, image.height() / factor),
                                     QPageSize::Point));
    }
    QPainter painter;
    if (!painter.begin(&writer))
        return false;
    if (layout != nullptr)
        detail::paint_fitted(painter, image);
    else
        painter.drawImage(QRectF(painter.viewport()), image);
    return painter.end();
}

}  // namespace

namespace detail {

bool page_layout(const QString& paper, bool landscape, double margin, QPageLayout& out)
{
    QPageSize::PageSizeId id;
    if (paper == QLatin1String("letter"))
        id = QPageSize::Letter;
    else if (paper == QLatin1String("legal"))
        id = QPageSize::Legal;
    else if (paper == QLatin1String("tabloid"))
        id = QPageSize::Tabloid;
    else if (paper == QLatin1String("a3"))
        id = QPageSize::A3;
    else if (paper == QLatin1String("a4"))
        id = QPageSize::A4;
    else if (paper == QLatin1String("a5"))
        id = QPageSize::A5;
    else
        return false;
    out = QPageLayout(QPageSize(id), landscape ? QPageLayout::Landscape : QPageLayout::Portrait,
                      QMarginsF(margin, margin, margin, margin), QPageLayout::Inch);
    return true;
}

void paint_fitted(QPainter& painter, const QImage& image)
{
    const QRect area = painter.viewport();
    const QSize size = image.size().scaled(area.size(), Qt::KeepAspectRatio);
    const int x = area.x() + (area.width() - size.width()) / 2;
    const int y = area.y() + (area.height() - size.height()) / 2;
    painter.setWindow(area);
    painter.setRenderHint(QPainter::SmoothPixmapTransform);
    painter.drawImage(QRect(x, y, size.width(), size.height()), image);
}

}  // namespace detail

QImage exact_page(const QImage& image, std::int32_t width, std::int32_t height)
{
    if (image.isNull() || width < 1 || height < 1)
        return QImage();
    QImage page = image.convertToFormat(QImage::Format_RGB32);
    page.setDevicePixelRatio(1.0);
    if (page.width() != width || page.height() != height)
        page = page.scaled(width, height, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    return page;
}

rust::Vec<std::uint8_t> png_bytes(const QImage& image)
{
    if (image.isNull())
        return {};
    QByteArray data;
    QBuffer buffer(&data);
    buffer.open(QIODevice::WriteOnly);
    const bool saved = image.save(&buffer, "PNG");
    buffer.close();
    if (!saved)
        return {};
    return to_vec(data);
}

bool save_image(const QImage& page, rust::Str path, rust::Str kind)
{
    const QString k = text(kind);
    if (k == QLatin1String("jpg") || k == QLatin1String("jpeg"))
        return page.save(text(path), "JPG", 92);
    return page.save(text(path), "PNG");
}

bool save_area(const QImage& image, std::int32_t width, std::int32_t height, rust::Str path,
               rust::Str fmt, rust::Str paper, bool landscape, double margin)
{
    const QImage page = exact_page(image, width, height);
    if (page.isNull())
        return false;
    if (text(fmt) == QLatin1String("pdf")) {
        QPageLayout layout;
        const bool has = detail::page_layout(text(paper), landscape, margin, layout);
        return save_pdf(page, text(path), kPdfPpi / 72, has ? &layout : nullptr);
    }
    return save_image(page, path, fmt);
}

QImage adjust_photo(const QImage& image, double bright, double contrast, double grey)
{
    QImage out = image.convertToFormat(QImage::Format_ARGB32_Premultiplied);
    QPainter painter(&out);
    if (grey > 0) {
        const QImage flat = image.convertToFormat(QImage::Format_Grayscale8);
        painter.setCompositionMode(QPainter::CompositionMode_SourceAtop);
        painter.setOpacity(std::min(1.0, grey));
        painter.drawImage(0, 0, flat.convertToFormat(QImage::Format_ARGB32));
    }
    if (contrast > 0) {
        const QImage copy = out.copy();
        painter.setCompositionMode(QPainter::CompositionMode_Overlay);
        painter.setOpacity(std::min(1.0, contrast));
        painter.drawImage(0, 0, copy);
    } else if (contrast < 0) {
        painter.setCompositionMode(QPainter::CompositionMode_SourceAtop);
        painter.setOpacity(std::min(1.0, -contrast) * 0.8);
        painter.fillRect(out.rect(), QColor(128, 128, 128));
    }
    if (bright != 0.0) {
        painter.setCompositionMode(QPainter::CompositionMode_SourceAtop);
        painter.setOpacity(std::min(1.0, std::fabs(bright)) * 0.8);
        painter.fillRect(out.rect(), bright > 0 ? QColor(255, 255, 255) : QColor(0, 0, 0));
    }
    painter.end();
    return out;
}

QImage matte(const QImage& on_black, const QImage& on_white)
{
    const QImage black = on_black.convertToFormat(QImage::Format_RGB32);
    QImage diff = on_white.convertToFormat(QImage::Format_RGB32);
    {
        QPainter painter(&diff);
        painter.setCompositionMode(QPainter::CompositionMode_Difference);
        painter.drawImage(0, 0, black);
        painter.end();
    }
    diff.invertPixels();
    // Python joins the two raw buffers and fails when they differ in length.
    if (black.isNull() || black.sizeInBytes() != diff.sizeInBytes()
        || black.bytesPerLine() != diff.bytesPerLine())
        return QImage();
    QImage out(black.width(), black.height(), QImage::Format_ARGB32_Premultiplied);
    const int per_line = black.bytesPerLine();
    for (int y = 0; y < black.height(); ++y) {
        const uchar* src = black.constScanLine(y);
        const uchar* d = diff.constScanLine(y);
        uchar* dst = out.scanLine(y);
        std::memcpy(dst, src, static_cast<std::size_t>(per_line));
        // The green of the inverted difference (all three channels match for a drawing on
        // black and on white) is the alpha.
        for (int x = 0; x + 3 < per_line; x += 4)
            dst[x + 3] = d[x + 1];
    }
    return out.convertToFormat(QImage::Format_ARGB32);
}

rust::Vec<std::uint8_t> with_key(rust::Str on_black, rust::Str on_white, rust::Str key)
{
    const QImage black(text(on_black));
    const QImage white(text(on_white));
    if (black.isNull() || white.isNull() || black.size() != white.size())
        return {};
    QImage image = matte(black, white);
    image.setText(QString::fromLatin1(kDevicePhotoKey), text(key));
    QByteArray data;
    QBuffer buffer(&data);
    buffer.open(QIODevice::WriteOnly);
    const bool saved = image.save(&buffer, "PNG");
    buffer.close();
    return saved ? to_vec(data) : rust::Vec<std::uint8_t>();
}

QImage load_picture(rust::Str path)
{
    return QImage(text(path));
}

// rust_install._ProfileHardwareBackend._image: the Device Mapping Editor's models hand a picture
// over as 16 bytes (width, height, bytes per line, format: four little-endian i32) and its bits.
QImage image_from_raw(rust::Slice<const std::uint8_t> raw)
{
    if (raw.size() < 16)
        return QImage();
    std::int32_t head[4];
    std::memcpy(head, raw.data(), sizeof(head));
    const std::int64_t width = head[0];
    const std::int64_t height = head[1];
    const std::int64_t per_line = head[2];
    if (width <= 0 || height <= 0 || per_line <= 0)
        return QImage();
    if (static_cast<std::int64_t>(raw.size()) - 16 < per_line * height)
        return QImage();
    const QImage view(raw.data() + 16, head[0], head[1], head[2], static_cast<QImage::Format>(head[3]));
    return view.copy();
}

// QImageReader(source).size() as pictureSize read it: (0, 0) when it is not a picture.
rust::Vec<std::int32_t> image_size(rust::Str source)
{
    rust::Vec<std::int32_t> out;
    const QSize size = QImageReader(text(source)).size();
    const bool ok = size.isValid() && size.width() > 0 && size.height() > 0;
    out.push_back(ok ? size.width() : 0);
    out.push_back(ok ? size.height() : 0);
    return out;
}

// QImageReader(source).text(key) as store.device_photo_key read it (str(... or "")).
rust::String image_text(rust::Str source, rust::Str key)
{
    const QString value = QImageReader(text(source)).text(text(key));
    return rust::String(value.toStdString());
}

rust::Vec<rust::String> image_formats()
{
    rust::Vec<rust::String> out;
    for (const QByteArray& name : QImageReader::supportedImageFormats())
        out.push_back(rust::String(name.toLower().toStdString()));
    return out;
}

rust::String color_at_image(const QImage& image, double x, double y)
{
    if (image.isNull())
        return rust::String();
    double ratio = image.devicePixelRatio();
    if (ratio == 0.0)
        ratio = 1.0;
    const double fx = std::trunc(x * ratio);
    const double fy = std::trunc(y * ratio);
    if (!(fx >= 0 && fx < image.width() && fy >= 0 && fy < image.height()))
        return rust::String();
    const QString name = image.pixelColor(static_cast<int>(fx), static_cast<int>(fy)).name().toUpper();
    return rust::String(name.toStdString());
}

rust::Vec<std::uint8_t> image_raw(const QImage& image)
{
    rust::Vec<std::uint8_t> out;
    auto put = [&out](const void* data, std::size_t n) {
        const auto* bytes = static_cast<const std::uint8_t*>(data);
        for (std::size_t i = 0; i < n; ++i)
            out.push_back(bytes[i]);
    };
    const std::int32_t head[3] = {image.width(), image.height(), static_cast<std::int32_t>(image.format())};
    put(head, sizeof(head));
    const double ratio = image.devicePixelRatio();
    put(&ratio, sizeof(ratio));
    const int row = image.depth() >= 8 ? image.width() * image.depth() / 8 : image.bytesPerLine();
    for (int y = 0; y < image.height(); ++y)
        put(image.constScanLine(y), static_cast<std::size_t>(row));
    return out;
}

QImage test_image(std::int32_t width, std::int32_t height, std::int32_t format, double dpr)
{
    static const QImage::Format formats[] = {QImage::Format_RGB32, QImage::Format_ARGB32,
                                             QImage::Format_ARGB32_Premultiplied,
                                             QImage::Format_Grayscale8};
    if (format < 1 || format > 4)
        return QImage();
    QImage image(width, height, formats[format - 1]);
    for (int y = 0; y < height; ++y) {
        for (int x = 0; x < width; ++x) {
            image.setPixelColor(x, y,
                                QColor((x * 37 + y * 11) % 256, (x * 5 + y * 53) % 256,
                                       (x * 91 + y * 7) % 256, 255 - ((x * 29 + y * 17) % 200)));
        }
    }
    if (dpr != 1.0)
        image.setDevicePixelRatio(dpr);
    return image;
}

}  // namespace gremlin_pictures
