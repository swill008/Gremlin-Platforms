"""Edits the real Xbox Setup and Home screenshots to show the proposed Xbox output switch."""

import sys

from PySide6.QtCore import QRect, QRectF, Qt
from PySide6.QtGui import QColor, QFont, QGuiApplication, QImage, QPainter, QPen

app = QGuiApplication(sys.argv)
SRC = "E:/RustBuild/tmp/piccmp-run/X226-2-xbox-setup.png"
HOME = "E:/RustBuild/tmp/piccmp-run/X226-1-home-xbox-selected.png"
OUT = "E:/RustBuild/tmp/piccmp-run/"
FG = QColor("#e6e6e6")
MUTED = QColor("#9a9a9a")
BLUE = QColor("#3b6cf6")


def font(px, bold=False):
    f = QFont("Segoe UI")
    f.setPixelSize(px)
    f.setBold(bold)
    return f


def setup(on):
    src = QImage(SRC).convertToFormat(QImage.Format.Format_ARGB32)
    w, h = src.width(), src.height()
    out = QImage(w, h, QImage.Format.Format_ARGB32)
    out.fill(QColor("#000000"))
    p = QPainter(out)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    # top: driver box, unchanged
    p.drawImage(QRect(0, 0, w, 76), src, QRect(0, 0, w, 76))
    # new row: Xbox output switch
    p.setFont(font(15))
    p.setPen(FG)
    p.drawText(QRect(16, 80, 150, 32), Qt.AlignmentFlag.AlignVCenter, "Xbox output")
    track = QRectF(172, 86, 44, 20)
    if on:
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(BLUE)
        p.drawRoundedRect(track, 10, 10)
        p.setBrush(QColor("#ffffff"))
        p.drawEllipse(QRectF(198, 89, 14, 14))
    else:
        p.setPen(QPen(QColor("#8a8a8a"), 2))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawRoundedRect(track, 10, 10)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("#c8c8c8"))
        p.drawEllipse(QRectF(176, 89, 14, 14))
    p.setPen(FG)
    p.drawText(QRect(226, 80, 60, 32), Qt.AlignmentFlag.AlignVCenter, "On" if on else "Off")
    # count row and hint, moved down 40 px
    p.drawImage(QRect(0, 116, w, 50), src, QRect(0, 76, w, 50))
    if on:
        p.drawImage(QRect(0, 166, w, 46), src, QRect(0, 120, w, 46))
    else:
        p.fillRect(QRect(150, 116, 130, 50), QColor(0, 0, 0, 140))  # pad count greyed
        p.setPen(MUTED)
        p.setFont(font(12))
        p.drawText(
            QRect(16, 168, w - 32, 44),
            Qt.TextFlag.TextWordWrap,
            "Xbox output is off: no Xbox pad is plugged in, so games see no Xbox "
            "controller. Map to Xbox bindings are kept and send nothing.",
        )
    # OK / Cancel, unchanged
    p.drawImage(QRect(0, 220, w, h - 220), src, QRect(0, 220, w, h - 220))
    p.end()
    out.save(OUT + ("XOFF-1-setup-on.png" if on else "XOFF-2-setup-off.png"))


def home_card_off():
    src = QImage(HOME).convertToFormat(QImage.Format.Format_ARGB32)
    out = src.copy()
    card = QRect(1196, 170, 281, 229)
    p = QPainter(out)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.fillRect(card, QColor("#000000"))
    p.setOpacity(0.55)
    p.drawImage(card, src, card)
    p.setOpacity(1.0)
    tag = QRectF(1404, 184, 60, 20)
    p.setPen(QPen(QColor("#b0b0b0"), 1))
    p.setBrush(QColor("#1b1b1b"))
    p.drawRoundedRect(tag, 4, 4)
    p.setFont(font(11))
    p.setPen(QColor("#d0d0d0"))
    p.drawText(tag, Qt.AlignmentFlag.AlignCenter, "Off")
    p.end()
    out.copy(QRect(0, 0, 1600, 450)).save(OUT + "XOFF-3-home-card-off.png")


setup(True)
setup(False)
home_card_off()
print("ok")
