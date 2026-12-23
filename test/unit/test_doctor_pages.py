# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The doctor covers every program-map page (01 S236).

Each part of the program registers its own doctor checks, and every check
names its page (`page: "NN"` in a non-test `.rs` file under native/crates).
A page in claude/program-map/ with no registered check must say why, in one
line: `Doctor checks: none, because <reason>.` This guard fails on a page
with neither, on a page with both (the reason is stale), on an empty reason
and on a `page: "NN"` that names no page. Pure file reading; no program start."""

from __future__ import annotations

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_MAP = _ROOT / "claude" / "program-map"
_CRATES = _ROOT / "native" / "crates"
_SKIP_DIRS = {"target", "tests", "testdata", "benches", "examples"}
_PAGE_FILE = re.compile(r"^(\d\d)-[\w-]+\.md$")
_PAGE_REF = re.compile(r'\bpage:\s*"(\d\d)"')
# The line may sit in a list and carry bold marks: "- **Doctor checks:** none, because
# ...".
_NONE = re.compile(
    r"^[ \t]*(?:[-*][ \t]+)?(?:\*\*)?Doctor checks:(?:\*\*)?[ \t]+none, "
    r"because(?P<reason>.*)$",
    re.MULTILINE,
)


def _is_test_file(path: Path, crates: Path) -> bool:
    parts = path.relative_to(crates).parts
    return (
        any(part in _SKIP_DIRS for part in parts[:-1])
        or path.name == "tests.rs"
        or path.stem.endswith("_tests")
    )


def pages(map_dir: Path) -> dict[str, str]:
    """Page number -> the page's text."""
    found = {}
    for path in sorted(map_dir.glob("*.md")):
        match = _PAGE_FILE.match(path.name)
        if match:
            found[match.group(1)] = path.read_text(encoding="utf-8")
    return found


def checked_pages(crates: Path) -> dict[str, list[str]]:
    """Page number -> the program files that register a check for it."""
    found: dict[str, list[str]] = {}
    for path in sorted(crates.rglob("*.rs")):
        if _is_test_file(path, crates):
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        for number in sorted(set(_PAGE_REF.findall(text))):
            found.setdefault(number, []).append(path.relative_to(crates).as_posix())
    return found


def problems(map_dir: Path, crates: Path) -> list[str]:
    """What the guard fails on, one line each."""
    known = pages(map_dir)
    checked = checked_pages(crates)
    out = []
    for number, text in known.items():
        reasons = [
            m.group("reason").strip().rstrip(".").strip() for m in _NONE.finditer(text)
        ]
        if number in checked and reasons:
            out.append(
                f"page {number}: has doctor checks ({', '.join(checked[number])}) and "
                "still "
                "says 'Doctor checks: none, because'; remove the line"
            )
        elif number not in checked and not reasons:
            out.append(
                f'page {number}: no doctor check registers page: "{number}" and the '
                "page has "
                "no 'Doctor checks: none, because <reason>.' line"
            )
        elif any(not reason for reason in reasons):
            out.append(f"page {number}: 'Doctor checks: none, because' gives no reason")
    for number, files in checked.items():
        if number not in known:
            out.append(
                f'page: "{number}" names no program-map page ({", ".join(files)})'
            )
    return out


def test_every_page_has_a_doctor_check_or_says_why_not() -> None:
    assert problems(_MAP, _CRATES) == []


def _tree(
    tmp_path: Path, pages_text: dict[str, str], rs: dict[str, str]
) -> tuple[Path, Path]:
    map_dir = tmp_path / "program-map"
    crates = tmp_path / "crates"
    map_dir.mkdir()
    for name, text in pages_text.items():
        (map_dir / name).write_text(text, encoding="utf-8")
    for name, text in rs.items():
        path = crates / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return map_dir, crates


_CHECK = 'DoctorCheck { page: "01", area: "folders", name: "Inside", run }'


def test_the_guard_fails_on_a_page_with_no_check_and_no_reason(tmp_path: Path) -> None:
    map_dir, crates = _tree(
        tmp_path,
        {
            "01-app-shell.md": "# 01\n",
            "02-devices-input.md": "# 02\n",
            "README.md": "x",
        },
        {"app/src/doctor_checks/folders.rs": _CHECK},
    )
    found = problems(map_dir, crates)
    assert len(found) == 1
    assert found[0].startswith("page 02: no doctor check")


def test_a_reason_or_a_check_satisfies_the_guard(tmp_path: Path) -> None:
    map_dir, crates = _tree(
        tmp_path,
        {
            "01-app-shell.md": "# 01\n",
            "02-devices-input.md": (
                "# 02\n\nDoctor checks: none, because it holds no state.\n"
            ),
            "03-modules.md": (
                "- **Doctor checks:** none, because the Library's checks cover it.\n"
            ),
        },
        {"app/src/doctor_checks/folders.rs": _CHECK},
    )
    assert problems(map_dir, crates) == []


def test_test_files_do_not_count_as_checks(tmp_path: Path) -> None:
    map_dir, crates = _tree(
        tmp_path,
        {"01-app-shell.md": "# 01\n"},
        {
            "app/src/doctor_checks/folders/tests.rs": _CHECK,
            "app/tests/doctor.rs": _CHECK,
            "app/src/doctor_tests.rs": _CHECK,
        },
    )
    assert problems(map_dir, crates) == [
        'page 01: no doctor check registers page: "01" and the page has no '
        "'Doctor checks: none, because <reason>.' line"
    ]


def test_a_stale_reason_an_empty_reason_and_an_unknown_page_fail(
    tmp_path: Path,
) -> None:
    map_dir, crates = _tree(
        tmp_path,
        {
            "01-app-shell.md": "Doctor checks: none, because nothing yet.\n",
            "02-devices-input.md": "Doctor checks: none, because .\n",
        },
        {"app/src/a.rs": _CHECK, "app/src/b.rs": 'page: "77"'},
    )
    found = problems(map_dir, crates)
    assert any(line.startswith("page 01: has doctor checks") for line in found), found
    assert any(
        line.startswith("page 02: 'Doctor checks: none, because' gives no reason")
        for line in found
    ), found
    assert any(
        line.startswith('page: "77" names no program-map page') for line in found
    ), found
    assert len(found) == 3
