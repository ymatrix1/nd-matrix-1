"""Unit tests for tools/testskip.py."""

from __future__ import annotations

import pytest
import testskip


def test_a_skip_is_a_skip_with_the_uniform_prefix(monkeypatch) -> None:
    monkeypatch.delenv(testskip.REQUIRE_ENV, raising=False)
    with pytest.raises(pytest.skip.Exception, match="^SKIPPED: no image$"):
        testskip.skip("no image")


def test_strict_mode_fails_instead(monkeypatch) -> None:
    monkeypatch.setenv(testskip.REQUIRE_ENV, "1")
    with pytest.raises(pytest.fail.Exception, match="a check was skipped: SKIPPED: no image"):
        testskip.skip("no image")
