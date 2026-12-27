#!/usr/bin/env python3
"""The Python side of `crates/nord-testskip`: a check that needs local firmware data did not run.

`skip(reason)` skips the test with the reason `SKIPPED: <reason>`, or fails it under
`NS4_REQUIRE_IMAGES=1`. pytest lists the reasons with `-rs`.
"""

from __future__ import annotations

import os
from typing import NoReturn

import pytest

REQUIRE_ENV = "NS4_REQUIRE_IMAGES"
PREFIX = "SKIPPED: "


def skip(reason: str) -> NoReturn:
    if os.environ.get(REQUIRE_ENV, "").strip() == "1":
        pytest.fail(f"{REQUIRE_ENV}=1, but a check was skipped: {PREFIX}{reason}", pytrace=False)
    pytest.skip(f"{PREFIX}{reason}")
