# -*- coding: utf-8; -*-
import logging
from unittest.mock import patch


def test_messages_reach_the_system_log(caplog):
    from gremlin import hidhide_driver as hh
    with caplog.at_level(logging.DEBUG, logger="system"):
        hh._hh_log("detail")
        hh._hh_log("step", logging.INFO)
    assert [(r.name, r.levelno, r.getMessage()) for r in caplog.records] == [
        ("system", logging.DEBUG, "HidHide detail"),
        ("system", logging.INFO, "HidHide step"),
    ]


def test_missing_driver_at_start_is_a_warning(caplog):
    from gremlin import hidhide_setup
    with patch.object(hidhide_setup, "ensure_options"), patch.object(
        hidhide_setup, "start_enabled", return_value=True
    ), patch.object(hidhide_setup, "driver_present", return_value=False):
        with caplog.at_level(logging.WARNING, logger="system"):
            hidhide_setup.apply_on_start()
    assert [r.getMessage() for r in caplog.records] == [
        "HidHide start skipped, driver not present",
    ]
