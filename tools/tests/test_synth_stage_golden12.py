import re
from pathlib import Path

import synth_stage_golden12 as gold

SYNTH = Path(__file__).resolve().parents[2] / "crates/nord-core/src/synth"


def words(text: str, name: str) -> list[int]:
    body = re.search(name + r": \[u32; \d+\] = \[(.*?)\];", text, re.S).group(1)
    return [int(x, 16) for x in re.findall(r"0x[0-9a-f]+", body)]


def test_committed_rust_tables_equal_the_model():
    seen = []
    for part, file in gold.PARTS.items():
        text = (SYNTH / file).read_text(encoding="utf-8")
        fresh = gold.rust(part)
        for name in re.findall(r"const (\w+): \[u32;", fresh):
            assert words(text, name) == words(fresh, name), name
            seen.append(name)
        for name, value in re.findall(r"const (\w+): u32 = (0x[0-9a-f]+);", fresh):
            assert re.search(name + r": u32 = " + value + ";", text), name
            seen.append(name)
    assert "SYNC_DT" in seen
    assert "SINE_OUT" in seen and "PULSE_OUT" in seen and "SYNC_OUT" in seen


def test_the_committed_files_stay_under_the_size_rule():
    for file in gold.PARTS.values():
        assert len((SYNTH / file).read_text(encoding="utf-8").splitlines()) <= 400, file


def test_pulse_rows_carry_their_word():
    assert {r[2] for r in gold.sync_rows(gold.SYNC_WORDS[0])} == {0x55555580}
