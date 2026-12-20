# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Fixtures: one program in test mode per test module (`program`; the History
tests change History for good, so a module starts clean), and per test a
`ui` whose extra windows are closed afterwards."""

from __future__ import annotations

from collections.abc import Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from .harness import Ui, exit_program


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("parity-ui-home"))
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        if started.client is not None:
            exit_program(started)  # the program ends itself; stop() then only
        started.stop()  # reaps the process and the output files


@pytest.fixture
def ui(program: Program) -> Iterator[Ui]:
    view = Ui(program)
    yield view
    view.close_all()
