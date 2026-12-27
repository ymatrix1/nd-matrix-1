"""`fw_wave/rate.rs` runs the WAVE stage at the rate of the oracle-checked model."""

import random
import re
from pathlib import Path

import synth_stage_super2 as s2
import synth_wave_oracle as oracle

RATE = Path(__file__).resolve().parents[2] / "crates/nord-core/src/synth/fw_wave/rate.rs"
#: SY frames of one pass (`strip_map.rs`, `synth-env-pass-period.md`).
FRAMES_PER_PASS = 2


def test_the_rust_rate_is_the_samples_of_one_model_pass():
    # the model equals the oracle stage `0x1247B6` word for word (`synth_wave_oracle.py`)
    rng = random.Random(1)
    lanes = oracle.random_lanes(rng, oracle.STAGE_WAVE in oracle.UNISON_STAGES)
    oracle.wave_bank.random_state(1, lanes)
    out, _, _ = oracle.wave_bank.stage_wave(lanes, s2.load_tables())
    per_lane = len(out[0])
    declared = re.search(r"const STAGE_PER_SY: f32 = ([0-9.]+);", RATE.read_text(encoding="utf-8"))
    assert len(out) == 2
    assert float(declared.group(1)) == per_lane / FRAMES_PER_PASS
