// SPDX-License-Identifier: GPL-3.0-only
// printImage: gremlin/ui/hardware_profile.py `print_area` and `print_image`.
#include "gremlin_pictures_shim.h"

#include <QtPrintSupport/QPrintDialog>
#include <QtPrintSupport/QPrinter>

namespace gremlin_pictures {

namespace {

// print_image: the picture as large as fits on the page (inside its margins), centred.
bool print_image(QPagedPaintDevice& printer, const QImage& image)
{
    if (image.isNull())
        return false;
    QPainter painter;
    if (!painter.begin(&printer))
        return false;
    detail::paint_fitted(painter, image);
    return painter.end();
}

}  // namespace

bool print_area(const QImage& image, std::int32_t width, std::int32_t height, rust::Str title,
                rust::Str paper, bool landscape, double margin, rust::Str pdf_path)
{
    const QImage page = exact_page(image, width, height);
    if (page.isNull())
        return false;
    QPrinter printer(QPrinter::HighResolution);
    const QString name = text(title);
    printer.setDocName(name.isEmpty() ? QStringLiteral("Device Map") : name);
    QPageLayout layout;
    if (detail::page_layout(text(paper), landscape, margin, layout))
        printer.setPageLayout(layout);
    else
        printer.setPageOrientation(page.width() > page.height() ? QPageLayout::Landscape
                                                                : QPageLayout::Portrait);
    if (pdf_path.size() > 0) {
        // The seam for tests: the printer writes a PDF file and no dialog opens.
        printer.setOutputFormat(QPrinter::PdfFormat);
        printer.setOutputFileName(text(pdf_path));
    } else {
        QPrintDialog dialog(&printer);
        dialog.setWindowTitle(QStringLiteral("Print Device Map"));
        if (dialog.exec() != QDialog::Accepted)
            return false;
    }
    return print_image(printer, page);
}

}  // namespace gremlin_pictures
