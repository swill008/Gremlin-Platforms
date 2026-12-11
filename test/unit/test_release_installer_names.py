"""The release carries the installer and the zip under the R2 name."""

import pathlib

_V = "${{ steps.version.outputs.version }}"
_ROOT = pathlib.Path(__file__).parents[2]


def test_workflow_attaches_the_r2_setup_name() -> None:
    text = (_ROOT / ".github" / "workflows" / "release-exe.yml").read_text("utf-8")
    r2 = f"dist/Gremlin-Platforms-R2-{_V}-Setup.exe"
    assert text.count(r2) == 2  # artifact + release
    assert "Gremlin-Platforms-R1-" not in text
    assert "tag_name: Gremlin-Platforms-R2-" in text
    assert rf"dist\Gremlin-Platforms-R2-{_V}.zip" in text
