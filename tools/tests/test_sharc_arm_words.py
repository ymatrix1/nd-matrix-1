"""Words of the ARM code image that `nord-sharc`'s runner constants are cited from.

Reads the constant from the Rust source and looks it up in the unpacked `bank0_CODE.bin`
(`NS4_FW_DIR`, else `target/fw_unpacked`; local only, D20), so a changed constant fails here.
Skips without the image.
"""

import os
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import testskip  # noqa: E402
from check_sy_return import arm_holds, rust_const  # noqa: E402

RUNNER = ROOT / "crates/nord-sharc/src/runner"


@pytest.fixture(scope="module")
def code() -> bytes:
    root = Path(os.environ.get("NS4_FW_DIR", ROOT / "target/fw_unpacked"))
    path = root / "bank0_CODE.bin"
    if not path.exists():
        testskip.skip(f"{path} is not there (local firmware only)")
    return path.read_bytes()


@pytest.mark.parametrize(
    ("source", "name"),
    [
        ("live_sy.rs", "STATE_IDLE"),
        ("live_sy.rs", "STATE_RESET"),
        ("live_sy.rs", "STATE_PREPARE"),
        ("live_sy.rs", "STATE_GO"),
        ("pcm_feed.rs", "UNITY_WORD"),
        ("pcm_feed.rs", "ZONE_BLOCK"),
    ],
)
def test_the_arm_image_holds_the_word(code: bytes, source: str, name: str) -> None:
    found = rust_const((RUNNER / source).read_text(encoding="utf-8"), name)
    assert found, f"{name} not in {source}"
    assert arm_holds(code, found[0]), f"{name} = {found[0]:#x}"
