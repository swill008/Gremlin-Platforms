# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Fixtures: one program in test mode for the whole run (`program`), and
per test a clean start (`gremlin`: the Run stopped, the profile loaded,
the fake devices at rest, the Run started)."""

from __future__ import annotations

from collections.abc import Iterator

import pytest

from .harness import AnotherCopyOpen, Gremlin, Program


@pytest.fixture(scope="session")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("behaviour-home"))
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        started.stop()


@pytest.fixture
def gremlin(program: Program, tmp_path_factory: pytest.TempPathFactory
            ) -> Iterator[Gremlin]:
    view = Gremlin(program, tmp_path_factory.mktemp("profile"))
    yield view
    program.call("run.stop")
    program.call("test.reset")
