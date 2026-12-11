# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Golden profile files (Rust port, decision 3a).

test/golden_files/profile/ holds profiles written by today's Python writer
(made by make_samples.py there). Two checks, of different weight:

1. MEANING (the check the Rust program must pass): load each sample, save it
   again, and the two files mean the same: same elements, attributes, text and
   order, whatever the layout (test/golden_files/compare.py).
2. BYTES (today's Python layout only): today's writer reproduces each sample
   byte for byte. This pins the minidom layout so a change to it is noticed.
   The Rust program is NOT held to this one.
"""

from __future__ import annotations

import pathlib
from xml.etree import ElementTree

import pytest

from gremlin import plugin_manager, shared_state
from gremlin.profile import Profile
from test.golden_files import compare

# The samples hold things the rule checks (gremlin/validate.py) call damage on
# purpose: a macro step that can't be read, Logical Device controls that
# don't exist, scripts whose files are absent.
pytestmark = pytest.mark.validate_off

GOLDEN = pathlib.Path(__file__).resolve().parents[1] / "golden_files" / "profile"
SAMPLES = sorted(GOLDEN.glob("*.xml"))

# Not saved by any profile: a placeholder the editor shows.
NOT_WRITTEN = {"reference"}


@pytest.fixture
def profile_slot() -> Profile:
    old = shared_state.current_profile
    made = Profile(bind=False)
    shared_state.current_profile = made
    yield made
    shared_state.current_profile = old


def _resave(sample: pathlib.Path, out: pathlib.Path) -> None:
    profile = Profile(bind=False)
    shared_state.current_profile = profile
    profile.from_xml(sample)
    profile.to_xml(out)


def test_samples_exist() -> None:
    assert {s.name for s in SAMPLES} >= {
        "actions_all.xml",
        "devices_mixed.xml",
        "empty.xml",
        "raw_xml.xml",
    }


@pytest.mark.parametrize("sample", SAMPLES, ids=lambda p: p.name)
def test_load_then_save_keeps_the_meaning(
    sample: pathlib.Path, tmp_path: pathlib.Path, profile_slot: Profile
) -> None:
    """Check 1: what the Rust program must pass."""
    out = tmp_path / sample.name
    _resave(sample, out)
    assert compare.same_xml(sample, out) == []


# Writer quirk Q1: raw XML kept as it was (an action of an unknown type, a
# macro step that can't be read) carries its old pretty-print white space, and
# every save adds two more blank indented lines per tag. The meaning is
# unchanged (check 1 passes), the bytes grow. Strict: when the quirk is fixed
# this test fails to say the mark can go.
_RAW_XML_GROWS = pytest.mark.xfail(
    strict=True, reason="Q1: raw XML kept as it was gains blank lines on each save"
)


def _sample_param(sample: pathlib.Path) -> object:
    if sample.name == "raw_xml.xml":
        return pytest.param(sample, id=sample.name, marks=_RAW_XML_GROWS)
    return pytest.param(sample, id=sample.name)


@pytest.mark.parametrize("sample", [_sample_param(s) for s in SAMPLES])
def test_python_writer_reproduces_the_sample_bytes(
    sample: pathlib.Path, tmp_path: pathlib.Path, profile_slot: Profile
) -> None:
    """Check 2: pins TODAY'S Python layout only. The Rust program is held to
    check 1 (meaning), not to this."""
    out = tmp_path / sample.name
    _resave(sample, out)
    assert out.read_bytes() == sample.read_bytes()


def test_raw_xml_grows_only_in_white_space(
    tmp_path: pathlib.Path, profile_slot: Profile
) -> None:
    """Q1 pinned: a second save of the raw sample is longer, never different
    in meaning."""
    sample = GOLDEN / "raw_xml.xml"
    first = tmp_path / "first.xml"
    second = tmp_path / "second.xml"
    _resave(sample, first)
    _resave(first, second)
    assert compare.same_xml(sample, second) == []
    assert second.stat().st_size > first.stat().st_size > sample.stat().st_size


def test_every_action_type_is_in_the_samples(profile_slot: Profile) -> None:
    tags = set(plugin_manager.PluginManager().tag_map) - NOT_WRITTEN
    found: set[str] = set()
    for sample in SAMPLES:
        root = ElementTree.fromstring(sample.read_bytes())
        found |= {a.get("type") for a in root.iter("action")}
    assert tags - found == set()


def test_unknown_action_is_in_the_samples() -> None:
    root = ElementTree.fromstring((GOLDEN / "raw_xml.xml").read_bytes())
    unknown = [a for a in root.iter("action") if a.get("type") == "future-gizmo"]
    assert len(unknown) == 1
    # Attribute order is kept as written (insertion order).
    assert list(unknown[0].find("settings").attrib) == ["zeta", "alpha", "mid"]


def test_compare_helper_sees_differences(tmp_path: pathlib.Path) -> None:
    a = tmp_path / "a.xml"
    b = tmp_path / "b.xml"
    a.write_text('<r x="1" y="2"><c>t</c><c/></r>', encoding="utf-8")
    b.write_text(
        '<?xml version="1.0" ?>\n<r y="2" x="1">\n  <c>t</c>\n  <c></c>\n</r>',
        encoding="utf-8",
    )
    assert compare.same_xml(a, b) == []
    b.write_text('<r x="1" y="2"><c>t </c><c/></r>', encoding="utf-8")
    assert compare.same_xml(a, b)
    b.write_text('<r x="1" y="2"><c/><c>t</c></r>', encoding="utf-8")
    assert compare.same_xml(a, b)
    assert compare.same_json({"a": 1, "b": [1, 2]}, {"b": [1, 2], "a": 1.0}) == []
    assert compare.same_json({"a": True}, {"a": 1})
    assert compare.same_json([1, 2], [2, 1])
