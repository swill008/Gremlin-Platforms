"""Esc closes the error dialog and the message box, as OK does (spec 01 S74)."""
from pathlib import Path

QML = Path(__file__).resolve().parents[2] / "qml"


def test_error_dialog_closes_on_escape() -> None:
    text = (QML / "ErrorDialog.qml").read_text(encoding="utf-8")
    assert "closePolicy: Popup.CloseOnEscape" in text


def test_message_box_closes_on_escape_even_when_held_open() -> None:
    text = (QML / "DismissibleDialog.qml").read_text(encoding="utf-8")
    line = next(row for row in text.splitlines() if "closePolicy:" in row)
    held = line.split("?", 1)[1].split(":", 1)[0]
    assert "CloseOnEscape" in held, line


def test_about_shows_release_name_from_the_backend() -> None:
    """About's release line comes from version.json's name, not typed text (01 S130)."""
    text = (QML / "DialogAbout.qml").read_text(encoding="utf-8")
    assert "backend.releaseName" in text
    assert '"R1' not in text
