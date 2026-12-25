"""Edits the user's Live Log Trace screenshot: three new Response Times rows, unticked."""

import sys

from PySide6.QtCore import QRect, QRectF, Qt
from PySide6.QtGui import QColor, QFont, QGuiApplication, QImage, QPainter, QPen

app = QGuiApplication(sys.argv)
SRC = r"E:\Claude\claude\42e8f3d889a738c5\6e77d552-aaea-4575-bc01-4be0f708d7d1\images\24.webp"
OUT = r"E:\RustBuild\tmp\piccmp-run\TRACE-new-rows.png"

img = QImage(SRC).convertToFormat(QImage.Format.Format_ARGB32)
print("size", img.width(), img.height())
bg = img.pixelColor(300, 1100)
fg = img.pixelColor(95, 940)  # sampled; replaced below by a fixed light grey if too dark
text_col = QColor("#e4e4e4")
step = 34
template = img.copy(QRect(55, 924, 385, 34))  # the "Devices" row: unticked box + text

p = QPainter(img)
p.setRenderHint(QPainter.RenderHint.Antialiasing)
p.setRenderHint(QPainter.RenderHint.TextAntialiasing)
f = QFont("Segoe UI")
f.setPixelSize(20)
labels = [
    "Device answers per build",
    "Lists and cards",
    "Live Log (read and draw)",
]
for i, label in enumerate(labels, start=1):
    y = 924 + step * i
    p.drawImage(55, y, template)
    p.fillRect(QRect(86, y + 2, 350, 30), bg)
    p.setFont(f)
    p.setPen(text_col)
    p.drawText(QRect(90, y, 350, 34), Qt.AlignmentFlag.AlignVCenter, label)

# "0 of 4" -> "0 of 7"
p.fillRect(QRect(380, 792, 52, 24), bg)
f2 = QFont("Segoe UI")
f2.setPixelSize(15)
p.setFont(f2)
p.setPen(QColor("#a8a8a8"))
p.drawText(QRect(380, 792, 48, 24), Qt.AlignmentFlag.AlignVCenter | Qt.AlignmentFlag.AlignRight, "0 of 7")

# mark the new rows
p.setPen(QPen(QColor("#f5c542"), 2))
p.setBrush(Qt.BrushStyle.NoBrush)
p.drawRoundedRect(QRectF(50, 924 + step - 2, 390, step * 3 + 4), 6, 6)
p.end()
img.save(OUT)
print("saved", OUT)
