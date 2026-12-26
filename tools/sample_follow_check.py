#!/usr/bin/env python3
"""How a sample layer follows its pitch after note on (vibrato, glide, Legato, Mono), asked of the
LLE: the facts `synth/sample_follow.rs` is built on.

Takes a plain case of `sample_pitch_native` (one SAMPLE layer A, no Unison, octave 0, no tune, a
sample whose zones differ per octave), patches the voice mode, glide and vibrato of the program and
reads the zone word, table entry and step of the SY voices. See
`docs/research/sample-pitch-census.md`.

    python tools/sample_follow_check.py NATIVE/cases.jsonl LLE_DIR --slug SLUG

The inputs name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import math
import subprocess
import tempfile
import zlib
from collections import Counter
from collections.abc import Callable, Sequence
from pathlib import Path

import lle_tiers
import sample_pitch_census as spc
import sample_tune_check as stc

# Byte 48 (CBIN header) + 327 is the synth section; layer A's block starts 248 bits in
# (`cbin/synth_preset.rs`). `(bit, width)`.
LAYER_A = (48 + 327) * 8 + 248
FIELDS = {
    "vibrato": (LAYER_A + 72, 3),
    "legato": (LAYER_A + 77, 1),
    "mono": (LAYER_A + 78, 1),
    "glide": (LAYER_A + 81, 7),
    "unison": (LAYER_A + 306, 2),
}
IDLE = (0, 0x200_0000)  # no step, or the step of exactly 1.0 of a slot that does not play
TOLERANCE_CENTS = 2.0
NOTE_TICKS, FIRST_TICK = 600, 2000


def patch(program: bytes, **fields: int) -> bytes:
    """`program` with layer A's named fields written, its checksum renewed."""
    out = bytearray(program)
    for name, value in fields.items():
        pos, width = FIELDS[name]
        for k in range(width):
            i, bit = pos + k, value >> (width - 1 - k) & 1
            out[i // 8] = out[i // 8] & ~(1 << (7 - i % 8)) | bit << (7 - i % 8)
    crc = zlib.crc32(bytes(out[stc.CHECKSUM_FROM :]))
    out[stc.CHECKSUM_AT : stc.CHECKSUM_AT + 4] = crc.to_bytes(4, "little")
    return bytes(out)


def slot_keys(key: int) -> list[int]:
    """The keys whose zones a Mono / Legato voice loads for a note on `key`."""
    pc = key % 12
    if key < 48:
        return [key, key + 12, key + 24, 84 + pc]
    if key < 96:
        return [48 + pc, 60 + pc, 72 + pc, 84 + pc]
    return [key - 36, key - 24, key - 12, key]


def slot_of(above: float) -> int:
    """The nearest octave slot, a half-way pitch staying in the lower one."""
    return min(3, max(0, math.ceil((above - 6.001) / 12.0)))


def voices(stdout: str, msgs: str) -> list[dict]:
    """Every voice with a zone word, playing or not."""
    words, zones = spc.read_words(stdout), spc.zone_words(msgs)
    return [
        {
            "voice": v,
            "word": word,
            "entry": words.get(spc.TABLE + v, 0) & 0x7FFF,
            "step": words.get(spc.STEP + spc.STEP_STRIDE * v, 0),
        }
        for v, word in sorted(zones.items())
    ]


def playing(state: list[dict]) -> list[tuple[int, dict]]:
    """`(slot, voice)` of the voices that play: a note's four slots are consecutive."""
    return [(v["voice"] % 4, v) for v in state if v["step"] not in IDLE]


def cents(step: int, want: float) -> float:
    return 1200.0 * math.log2(step / want)


class Case:
    """The measured steps of single Poly notes, and the runs of one program."""

    def __init__(self, base: bytes, run: Callable[..., tuple[list[dict], Counter]]):
        self.base, self.run = base, run
        self.poly: dict[int, dict] = {}

    def state(self, program: bytes, keys: Sequence[int], tick: int | None = None) -> list[dict]:
        # late enough that the crossfade of a change of slot is over
        tick = tick or FIRST_TICK + NOTE_TICKS * len(keys) + 800
        return self.run(program, keys, tick)[0]

    def reference(self, key: int) -> dict:
        """The one voice of a Poly note on `key`."""
        if key not in self.poly:
            sounding = playing(self.state(self.base, [key]))
            if len(sounding) != 1:
                raise SystemExit(f"key {key}: {len(sounding)} voices, the case must sound one")
            self.poly[key] = sounding[0][1]
        return self.poly[key]

    def slot_verdict(self, state: list[dict], first: int, pitch: float) -> str:
        """`ok`, or why the playing slot is not the one of `pitch` over the ladder of `first`."""
        keys = slot_keys(first)
        slot = slot_of(pitch - keys[0])
        sounding = playing(state)
        if [s for s, _ in sounding] != [slot]:
            return f"NOT slot {slot}: slots {[s for s, _ in sounding]} play"
        voice, ref = sounding[0][1], self.reference(keys[slot])
        off = cents(voice["step"], ref["step"] * 2.0 ** ((pitch - keys[slot]) / 12.0))
        if voice["word"] != ref["word"]:
            return f"NOT the zone of key {keys[slot]}"
        return "ok" if abs(off) < TOLERANCE_CENTS else f"NOT the pitch: {off:+.1f} cents"


# (keys held in turn, coarse tune): both sides of the half-way point, down, past the ladder's ends
LEGATO = [
    ([48, 53], 0),
    ([48, 54], 0),
    ([48, 55], 0),
    ([48, 60], 0),
    ([48, 66], 0),
    ([48, 67], 0),
    ([48, 78], 0),
    ([48, 79], 0),
    ([48, 40], 0),
    ([48, 60, 55], 0),
    ([48, 60, 54], 0),
    ([55, 36], 0),
    ([36, 66], 0),
    ([36, 72], 0),
    ([100, 70], 0),
    ([30], 0),
    ([96], 0),
    ([100], 0),
    ([60], 7),
    ([48, 55], -7),
]
GLIDE_TICKS = [2700, 3800, 4600, 5200, 5800, 5900, 6000, 6200, 7000, 9000]
VIBRATO_TICKS = [2400, 3000, 3600, 4200]


def check(case: Case) -> tuple[list[str], int]:
    """One line per measurement and the number that did not match."""
    lines: list[str] = []
    legato = patch(case.base, legato=1)
    with cf.ThreadPoolExecutor(4) as pool:
        held = list(pool.map(lambda c: case.state(stc.set_tune(legato, c[1], 0), c[0]), LEGATO))
    for (keys, coarse), state in zip(LEGATO, held, strict=True):
        verdict = case.slot_verdict(state, keys[0], keys[-1] + coarse)
        tune = f" coarse {coarse:+d}" if coarse else ""
        lines.append(f"legato {'>'.join(map(str, keys))}{tune}: {verdict}")

    # A glide: the table entry is the pitch of the moment, the slot follows it.
    low, high = case.reference(48)["entry"], case.reference(60)["entry"]
    program = patch(case.base, legato=1, glide=90)
    with cf.ThreadPoolExecutor(4) as pool:
        states = list(pool.map(lambda t: case.state(program, [48, 72], t), GLIDE_TICKS))
    seen = set()
    for tick, state in zip(GLIDE_TICKS, states, strict=True):
        sounding = playing(state)
        if len(sounding) != 1:
            lines.append(f"glide 48>72 tick {tick}: {len(sounding)} slots, the crossfade")
            continue
        pitch = 48 + (sounding[0][1]["entry"] - low) * 12.0 / (high - low)
        slot = slot_of(pitch - 48)
        seen.add(sounding[0][0])
        verdict = "ok" if sounding[0][0] == slot else f"NOT slot {slot}"
        lines.append(f"glide 48>72 tick {tick}: pitch {pitch:.2f} slot {sounding[0][0]} {verdict}")
    lines.append(f"glide 48>72 crossed slots: {'ok' if len(seen) > 1 else 'NOT'} {sorted(seen)}")

    program = patch(case.base, vibrato=1)
    steps = {playing(case.state(program, [60], t))[0][1]["step"] for t in VIBRATO_TICKS}
    lines.append(f"vibrato moves the step: {'ok' if len(steps) > 2 else 'NOT'}")

    program = patch(case.base, legato=1)
    one = case.run(program, [48], 3600)[1]
    two = case.run(program, [48, 72], 3600)[1]
    silent = one == two
    lines.append(f"a legato note writes nothing to SY: {'ok' if silent else 'NOT'}")
    return lines, sum("NOT" in line for line in lines)


def sent(msgs: str) -> Counter:
    """The `WORD=VALUE` messages of a run, without their passes."""
    return Counter(m.split(":", 1)[1] for m in msgs.split() if ":" in m)


def lle_runner(
    binary: Path, lle_dir: Path, case: dict
) -> Callable[..., tuple[list[dict], Counter]]:
    def run(program: bytes, keys: Sequence[int], ticks: int) -> tuple[list[dict], Counter]:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / Path(case["program"]).name
            path.write_bytes(program)
            image = spc.image_dir(lle_dir, Path(tmp) / "img", path)
            msgs = Path(tmp) / "msgs"
            cmd = [str(binary), "--dir", str(image), "--ticks", str(ticks), "--runs", "1"]
            cmd += ["--keep-boot-ports", "--volume", "127", "--sample", case["sample"]]
            cmd += ["--dump-msgs", str(msgs), *lle_tiers.flags()]
            for i, key in enumerate(keys):
                cmd += ["--note-on", f"{FIRST_TICK + NOTE_TICKS * i}:{key}:100"]
            for probe in spc.probes():
                cmd += ["--probe", probe]
            done = subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=True)
            text = (msgs / "sy.msgs").read_text()
        return voices(done.stdout, text), sent(text)

    return run


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("--slug", required=True)
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    case = next(c for c in cases if c["slug"] == ns.slug)
    base = Path(case["program"]).read_bytes()
    plain = all(stc.read_field(base, f) == 0 for f in (*FIELDS.values(), stc.COARSE, stc.FINE))
    if not plain:
        raise SystemExit(f"{ns.slug}: layer A already has a voice mode, glide, vibrato or tune")
    lines, failed = check(Case(base, lle_runner(ns.binary, ns.lle_dir, case)))
    print("\n".join(lines))
    print(f"{failed} of {len(lines)} lines not as expected")
    return int(failed > 0)


if __name__ == "__main__":
    raise SystemExit(main())
