# SPDX-License-Identifier: GPL-3.0-only
"""Writes the golden pair for unknown top-level sections of a profile file.

Run from the repository root with the Poetry venv Python (re-runnable):

    python test/golden_files/profile_sections/make_sections.py

Sets a temporary USERPROFILE, uses the fake joystick/vJoy driver, loads
sections_in.xml (unknown top-level sections with attributes, text, children, a
namespace and comments) with ``Profile.from_xml`` and saves it with
``Profile.to_xml`` to sections_out.xml. Today's Python drops every unknown
top-level section on save (``_xml_text`` builds the file from the model).
"""

from __future__ import annotations

import importlib.util
import os
import pathlib
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="golden-sections-")
sys.path.insert(0, str(ROOT))

SOURCE = """<?xml version="1.0" ?>
<!-- a comment before the root -->
<profile version="16" xmlns:x="urn:a" extra="1">
    <!-- a comment inside -->
    <future-section kind="a" x:flag="1">
        some text
        <item id="1">one</item>
        <item id="2"/>
    </future-section>
    <x:namespaced y="2"><x:inner>t</x:inner></x:namespaced>
    <inputs/>
    <settings>
        <startup-mode>Last Active</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
        <note>unknown child of settings</note>
    </settings>
    <library/>
    <modes><mode>Default</mode></modes>
    <trailing-section>last</trailing-section>
</profile>
"""


def main() -> None:
    spec = importlib.util.spec_from_file_location(
        "golden_fake_hardware", ROOT / "test" / "fake_hardware.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.install(vjoy_ids=(1,))
    sys.path.insert(0, str(ROOT / "test" / "golden_files"))
    import golden_boot  # noqa: F401  # isort: skip (side effects; first)
    import gremlin.profile

    source = HERE / "sections_in.xml"
    source.write_text(SOURCE, encoding="utf-8", newline="")
    profile = gremlin.profile.Profile()
    profile.from_xml(source)
    out = HERE / "sections_out.xml"
    profile.to_xml(out)
    print("wrote", out.relative_to(ROOT), out.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    os._exit(0)
