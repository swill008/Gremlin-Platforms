# -*- coding: utf-8; -*-
from pathlib import Path

from gremlin import util


def test_user_data_lives_in_gremlin_platforms() -> None:
    # The test setup replaces userprofile_path with a temp folder; check the source.
    assert util.USER_DATA_FOLDER == "Gremlin Platforms"
    source = Path(util.__file__).read_text(encoding="utf-8")
    assert "/ USER_DATA_FOLDER).resolve()" in source
