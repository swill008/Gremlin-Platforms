// SPDX-License-Identifier: GPL-3.0-only
// The Device Mapping Editor's Qt picture work (stage J1 group H), ported from
// gremlin/ui/hardware_profile.py, gremlin/ui/device_photo.py and gremlin/ui/util.py
// (see src/pictures_ffi.rs for the Python each function matches).
#pragma once
#include <QtCore/QString>
#include <QtGui/QImage>
#include <QtGui/QPageLayout>
#include <QtGui/QPainter>
#include <cstddef>
#include <cstdint>

#include "rust/cxx.h"

namespace gremlin_pictures {

// Rust text (UTF-8, not NUL-ended) as a QString.
inline QString text(rust::Str s)
{
    return QString::fromUtf8(s.data(), static_cast<qsizetype>(s.size()));
}

// pictures.cpp
QImage exact_page(const QImage& image, std::int32_t width, std::int32_t height);
rust::Vec<std::uint8_t> png_bytes(const QImage& image);
bool save_image(const QImage& page, rust::Str path, rust::Str kind);
bool save_area(const QImage& image, std::int32_t width, std::int32_t height, rust::Str path,
               rust::Str fmt, rust::Str paper, bool landscape, double margin);
QImage adjust_photo(const QImage& image, double bright, double contrast, double grey);
QImage matte(const QImage& on_black, const QImage& on_white);
rust::Vec<std::uint8_t> with_key(rust::Str on_black, rust::Str on_white, rust::Str key);
QImage load_picture(rust::Str path);
rust::String color_at_image(const QImage& image, double x, double y);
// The Device Mapping Editor's models' picture (16 bytes of header: width, height, bytes per
// line and format as little-endian i32, then the bits) as a picture; null when it is cut short.
QImage image_from_raw(rust::Slice<const std::uint8_t> raw);
// QImageReader(source).size(): [width, height], [0, 0] when unreadable.
rust::Vec<std::int32_t> image_size(rust::Str source);
// QImageReader(source).text(key): "" when there is none or the file is not a picture.
rust::String image_text(rust::Str source, rust::Str key);
// QImageReader.supportedImageFormats(): the lower-case format names Qt reads here.
rust::Vec<rust::String> image_formats();
// The picture as header (width, height, format: three little-endian i32, then the device pixel
// ratio as an f64) and the pixels of each row without its padding.
rust::Vec<std::uint8_t> image_raw(const QImage& image);
// Test seam: a picture of the test pattern (format 1 RGB32, 2 ARGB32, 3 ARGB32_Premultiplied,
// 4 Grayscale8).
QImage test_image(std::int32_t width, std::int32_t height, std::int32_t format, double dpr);

// print.cpp
bool print_area(const QImage& image, std::int32_t width, std::int32_t height, rust::Str title,
                rust::Str paper, bool landscape, double margin, rust::Str pdf_path);

// clipboard.cpp
bool clipboard_has_image();
bool clipboard_pictures(rust::Vec<rust::String>& files, QImage& image);
void clipboard_clear_for_test();
void clipboard_set_image_for_test(const QImage& image);
void clipboard_set_files_for_test(const rust::Vec<rust::String>& files);

// window_grab.cpp
rust::String color_at_window(std::size_t window, double x, double y);
// The one rule every test seam obeys: only the off-screen platform (its clipboard and windows
// live in the process). Anything else, an empty name included, is refused.
bool test_seam_allowed(rust::Str platform);
rust::String test_app_start();
std::size_t test_window_new(std::int32_t width, std::int32_t height, std::uint32_t colour,
                            bool with_frame);
double test_window_frame_opacity(std::size_t window);
void test_window_free(std::size_t window);

// Shared by pictures.cpp and print.cpp.
namespace detail {
// util.page_layout: false for "fit" (the page takes the picture's own shape).
bool page_layout(const QString& paper, bool landscape, double margin, QPageLayout& out);
// util.paint_fitted.
void paint_fitted(QPainter& painter, const QImage& image);
}  // namespace detail
}  // namespace gremlin_pictures
