# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What to say when a file can't be written: which file, which folder and
why (07 Q19; templates too, 07 S80). No UI imports."""

from __future__ import annotations

from pathlib import Path


def _write_problem(
    path: Path, fallback: str = "the picture could not be written there"
) -> str:
    """Why a file could not be written at path, in a few words."""
    folder = path.parent
    if not str(path) or not folder.is_dir():
        return "the folder does not exist"
    if path.is_dir():
        return "a folder has that name"
    if path.exists():
        try:
            with open(path, "r+b"):
                pass
        except PermissionError:
            return "the file is read-only or open in another program"
        except OSError as exc:
            return str(exc.strerror or exc)
    else:
        import tempfile

        try:
            with tempfile.TemporaryFile(dir=folder):
                pass
        except PermissionError:
            return "the folder is read-only"
        except OSError as exc:
            return str(exc.strerror or exc)
    return fallback


def export_failure(
    path: Path,
    lead: str = "Export failed.",
    reason: str = "",
    fallback: str = "the picture could not be written there",
) -> str:
    """What the Device Mapping Editor says when a file can't be written: which file,
    which folder and why (07 Q19; templates too, 07 S80)."""
    path = Path(path)
    why = reason or _write_problem(path, fallback)
    return f"{lead} {path.name} could not be written to {path.parent}: {why}."
