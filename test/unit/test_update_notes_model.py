# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""01 S133 (D-01-UPDATE-NOTES, D-01-UPDATE-WHATSNEW, D-01-UPDATE-NOTES-CACHE):
the Update window's release notes: only each release's What's new, with small
headings. The Rust UpdateModel over a stand-in for Python's side
(test/rust_update.py): nothing goes out, the stand-in hands over GitHub's
replies. The Markdown renderer has its own tests in native/crates/ui (notes.rs).
"""

from __future__ import annotations

import sys

sys.path.append(".")

import pathlib
import re

import pytest
import rust_update  # pyright: ignore[reportMissingImports]  (test/)
from rust_update import release_doc  # pyright: ignore[reportMissingImports]

from gremlin import updater

_ROOT = pathlib.Path(__file__).resolve().parents[2]
# A release text as the release workflow builds it: install steps first,
# then the version's release-notes file (D-REL-NOTES-FILES).
_INSTALL = (
    "## How to install\n\n"
    "Installer: run `Gremlin-Platforms-R2-{v}-Setup.exe`.\n\n"
    "Portable: unzip anywhere.\n\n"
)


def _release_text(version: str) -> str:
    notes = (_ROOT / "release-notes" / f"{version}.md").read_text(encoding="utf-8")
    return _INSTALL.format(v=version) + notes + "\n## Checksums\n\nsha256 abc\n"


def _new(version: str, *points: str) -> str:
    return f"## What's new in {version}\n\n" + "".join(f"- {p}\n" for p in points)


def _plain(html: str) -> str:
    return re.sub(r"<[^>]+>", "", html)


@pytest.fixture
def update(tmp_path: pathlib.Path) -> rust_update.Update:
    return rust_update.Update(rust_update.FakeBackend(tmp_path))


def _notes(update: rust_update.Update) -> str:
    return str(update.prop("releaseNotes"))


def test_one_newer_release_shows_only_its_whats_new(update) -> None:  # noqa: ANN001
    body = _release_text("1.0.27")
    update.tell(release_doc("1.0.27", body))
    update.tell_list([release_doc("1.0.27", body)])
    update.check()
    assert update.state == "available" and update.offers == 1
    html = _notes(update)
    text = _plain(html)
    # Only What's new: no install text, no checksums, no version line.
    for gone in ("Installer", "How to install", "Checksums", "sha256", "#", "**"):
        assert gone not in text, gone
    assert "What's new" not in text and "<hr" not in html
    assert text.strip()


def test_skipped_versions_show_newest_first_in_one_request(
    tmp_path: pathlib.Path,
) -> None:
    update = rust_update.Update(rust_update.FakeBackend(tmp_path, running="1.0.25"))
    update.tell(release_doc("1.0.27", _release_text("1.0.27")))
    update.tell_list([
        release_doc("1.0.27", _release_text("1.0.27")),
        release_doc("1.0.26", _release_text("1.0.26")),
        release_doc("1.0.25", "Running"),
    ])
    update.check()
    html = _notes(update)
    text = _plain(html)
    # Each version's What's new under a small, muted line, newest first, with a
    # thin rule between them; the running version's notes are not there.
    assert text.count("What's new in") == 2
    assert text.index("What's new in 1.0.27") < text.index("What's new in 1.0.26")
    assert html.count("<hr") == 1 and "Running" not in text
    # One request for the check, one for the whole list.
    urls = [u for u, _ in update.backend.fetched]
    assert urls == [
        updater.feed_url(""), updater.notes_url(updater.feed_url("")),
    ]


def test_the_check_and_the_list_have_their_waits(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.1", ""))
    update.check()
    waits = [ms for _, ms in update.backend.fetched]
    # The check gives up after 10 s; the start-up check waits about 5 s for the
    # list of skipped versions.
    assert waits == [10000, 5000]


def test_an_old_release_without_whats_new_says_unavailable(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.1", "Just some words, no heading."))
    update.tell_list([release_doc("1.0.1", "Just some words, no heading.")])
    update.check()
    assert update.state == "available" and _notes(update) == ""


def test_the_full_notes_link_goes_to_the_newest_release(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.27", _release_text("1.0.27")))
    update.tell_list([release_doc("1.0.27", "x"), release_doc("1.0.26", "y")])
    update.check()
    page = "https://github.com/x/y/releases/tag/1.0.27"
    assert update.prop("releasePageUrl") == page
    update.run("updater.openReleasePage()")
    assert update.backend.opened == [page]


def test_a_release_page_that_isnt_https_is_never_opened(update) -> None:  # noqa: ANN001
    doc = release_doc("1.0.1", "")
    doc["html_url"] = "javascript:alert(1)"
    update.tell(doc)
    update.check()
    assert update.prop("releasePageUrl") == updater.RELEASES_PAGE_URL


def test_no_notes_or_no_network_leaves_updating_working(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.1", None, setup=True))
    update.backend.answers[updater.notes_url(updater.feed_url(""))] = OSError(
        "Host not found"
    )
    update.check()
    assert _notes(update) == ""  # the window says "Release notes unavailable."
    assert update.state == "available" and update.prop("canInstall") is True


def test_unsafe_markup_is_dropped(update) -> None:  # noqa: ANN001
    body = (
        "## What's new in 1.0.1\n\n"
        "- Fixed <b>it</b>.<script>alert(1)</script>\n"
        "- <!-- hidden -->![screenshot](https://evil.example/x.png)\n"
        '- <img src="https://evil.example/y.png"><iframe src="x"></iframe>\n'
        "- See [the page](javascript:alert(2)) and [help](https://example.org/h)\n"
        "- Your name becomes `<user>`\n"
    )
    update.tell(release_doc("1.0.1", body))
    update.tell_list([release_doc("1.0.1", body)])
    update.check()
    html = _notes(update)
    for gone in ("<script", "alert", "hidden", "evil.example", "iframe", "<img",
                 "javascript"):
        assert gone not in html, gone
    text = _plain(html)
    assert "Fixed it." in text and "screenshot" in text and "the page" in text
    assert '<a href="https://example.org/h">help</a>' in html
    assert "<code>&lt;user&gt;</code>" in html


def test_a_list_that_fails_shows_the_own_notes(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.1", _new("1.0.1", "Own point")))
    update.backend.answers[updater.notes_url(updater.feed_url(""))] = TimeoutError(
        "timed out"
    )
    update.check()
    assert update.state == "available" and "Own point" in _notes(update)
    # The window opened once, filled, and is never refilled while open.
    assert update.offers == 1
    rust_update.settle(100)
    assert update.offers == 1


def test_a_list_that_is_not_json_shows_the_own_notes(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.1", _new("1.0.1", "Own point")))
    update.backend.answers[updater.notes_url(updater.feed_url(""))] = b"<html>"
    update.check()
    assert "Own point" in _notes(update)


def test_startup_check_stays_silent_and_asks_for_no_notes(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.0", "Same"))
    update.check(manual=False)
    assert update.state == "upToDate" and update.offers == 0
    assert len(update.backend.fetched) == 1
    # A failed start-up check stays quiet; a manual one says why.
    update.backend.answers.clear()
    update.check(manual=False)
    assert update.state == "error" and update.offers == 0
    update.check(manual=True)
    assert update.state == "error" and update.offers == 1


def test_startup_check_of_a_skipped_version_asks_for_no_notes(update) -> None:  # noqa: ANN001
    update.backend.skipped = "1.0.1"
    update.tell(release_doc("1.0.1", _new("1.0.1", "One")))
    update.check(manual=False)
    assert update.offers == 0 and len(update.backend.fetched) == 1
    # Skipping a version is remembered through the settings.
    update.backend.skipped = ""
    update.check(manual=True)
    update.run("updater.skipVersion()")
    assert update.backend.skipped == "1.0.1"


def test_an_offline_run_sends_no_requests(update) -> None:  # noqa: ANN001
    update.backend.is_offline = True
    update.tell(release_doc("1.0.1", _new("1.0.1", "One")))
    update.run("updater.check(true)")
    # Decided at once, with no worker and no request.
    assert update.state == "error" and update.backend.fetched == []
    assert update.prop("errorText") == "Offline: the update check is turned off here."
    assert update.offers == 1


def test_the_window_opens_once_with_every_version(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.3", _new("1.0.3", "Three")))
    update.tell_list([
        release_doc("1.0.3", _new("1.0.3", "Three")),
        release_doc("1.0.2", _new("1.0.2", "Two")),
        release_doc("1.0.1", _new("1.0.1", "One")),
    ])
    update.check()
    assert update.offers == 1
    text = _plain(_notes(update))
    assert all(word in text for word in ("Three", "Two", "One"))
    # The states it went through: checking, then available (never a refill).
    rust_update.settle(50)
    assert list(update.root.property("states").toVariant()).count("available") == 1


def test_opening_again_uses_the_kept_notes(update) -> None:  # noqa: ANN001
    update.tell(release_doc("1.0.1", _new("1.0.1", "First")))
    update.tell_list([release_doc("1.0.1", _new("1.0.1", "First"))])
    update.check()
    first = _notes(update)
    assert "First" in first
    # The list changed meanwhile: the kept notes show at once, the same.
    update.tell_list([release_doc("1.0.1", _new("1.0.1", "Second"))])
    update.check()
    assert _notes(update) == first
