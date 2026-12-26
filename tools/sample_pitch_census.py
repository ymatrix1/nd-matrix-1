#!/usr/bin/env python3
"""Census: the step and zone word of every SAMPLE voice, LLE against the native engine.

The native side comes from `sample_pitch_native` (one case per program and sample). For each case
and key this runs `lle_engine_run` with that program in the EEPROM and that sample bound to every
SAMPLE layer, then reads from the SY: the pitch table `DM(0x9354A + v)` (written by the voice
cores), the step `DM(0x9242D + 0x38 v)` and the zone pitch word the ARM sent. See
`docs/research/sample-pitch-census.md`.

    python tools/sample_pitch_census.py NATIVE/cases.jsonl LLE_DIR OUT.jsonl [--jobs 4]

The inputs and the output name vendor programs and sounds: keep them out of the repository (D20).
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import json
import math
import re
import subprocess
import tempfile
from pathlib import Path

import lle_tiers
import make_program_eeprom as mpe

TABLE = 0x9354A  # pitch entries, one word per SY voice
STEP = 0x9242D  # step word of voice 0; records are 0x38 apart
STEP_STRIDE = 0x38
KERNEL = 0x9243B  # kernel table base of voice 0, records `STEP_STRIDE` apart
KERNEL_BASE, KERNEL_SIZE = 0xE3400, 0xC00  # kernel k is at `KERNEL_BASE + KERNEL_SIZE * k`
PAIR = 0x9219E  # pair block of voices 0 and 1; word 8 (and 9) is the zone pitch word
PAIR_STRIDE = 22
UNITY = 0x3D4CCCCD  # 0.05: the word the ARM boot writes to every voice
VOICES = 16
SY_RATE = 43402.34375  # the SY frame rate the zone words are referred to
NOTE_TICK = 2000
TICKS = 2600
PROBE = re.compile(r"^probe sy:0x([0-9a-f]+)\+\d+: .*last \[([0-9a-f ]+)\]")
MSG = re.compile(r"^--msg (\d+):0x([0-9a-f]+)=0x([0-9a-f]+)")


def word_address(voice: int) -> int:
    """DM address of the zone pitch word of SY voice `voice`."""
    return PAIR + PAIR_STRIDE * (voice // 2) + 8 + voice % 2


def probes() -> list[str]:
    """The `--probe` arguments: the table in windows of 8, then one step and one kernel word per
    voice."""
    out = [f"sy:0x{TABLE + i:x}:8" for i in range(0, VOICES, 8)]
    return out + [f"sy:0x{a + STEP_STRIDE * v:x}:1" for a in (STEP, KERNEL) for v in range(VOICES)]


def read_words(stdout: str) -> dict[int, int]:
    """`address -> last value` of every probed word."""
    words: dict[int, int] = {}
    for line in stdout.splitlines():
        if m := PROBE.match(line):
            base = int(m[1], 16)
            words.update({base + i: int(w, 16) for i, w in enumerate(m[2].split())})
    return words


def zone_words(msgs: str) -> dict[int, int]:
    """`voice -> zone pitch word`: the last value sent that is not the boot's 0.05."""
    at = {word_address(v): v for v in range(VOICES)}
    out: dict[int, int] = {}
    for line in msgs.splitlines():
        if (m := MSG.match(line)) and (v := at.get(int(m[2], 16))) is not None:
            if (value := int(m[3], 16)) != UNITY:
                out[v] = value
    return out


def lle_voices(stdout: str, msgs: str) -> list[dict]:
    """The sounding SY voices: one with a zone word, a table entry and a step."""
    words, zones = read_words(stdout), zone_words(msgs)
    out = []
    for v, word in sorted(zones.items()):
        entry = words.get(TABLE + v, 0) & 0xFFFF
        step = words.get(STEP + STEP_STRIDE * v, 0)
        # An entry with the FPACK sign bit is no forward pitch (one program, step exactly 1.0).
        if entry and step and not entry & 0x8000:
            # the step word is source frames per interrupt (two output frames) in Q24
            voice = {"voice": v, "entry": entry, "word": word, "step43": step / 2**25}
            if base := words.get(KERNEL + STEP_STRIDE * v, 0):
                voice["kernel"] = (base - KERNEL_BASE) // KERNEL_SIZE
            out.append(voice)
    return out


def pitch(voice: dict, zone: dict) -> float:
    """The note a voice sounds, in semitones: the zone's root plus how far the step is from
    playing that zone's recording at its own rate."""
    return zone["root"] + 12.0 * math.log2(voice["step43"] * SY_RATE / zone["rate"])


def compare(native_layers: list[dict], lle: list[dict], zones: list[dict]) -> dict:
    """The LLE voices paired one to one with the native voices (they carry no shared id): the
    pairs on the same zone word first, then the closest sounding pitch. A word none of the
    sample's zones gives is counted in `unknown`; a voice left without a native voice of its own
    in `unmatched`, so a native voice never answers for two; a native voice left without an LLE
    voice in `extra`."""
    by_word = {z["word"]: z for z in zones}
    native = [v for layer in native_layers for v in layer["voices"]]
    known = [(v, pitch(v, by_word[v["word"]])) for v in lle if v["word"] in by_word]
    pairs = sorted(
        (n["word"] != v["word"], abs(pitch(n, n) - heard), i, j)
        for i, (v, heard) in enumerate(known)
        for j, n in enumerate(native)
    )
    match, taken = {}, set()
    for _, _, i, j in pairs:
        if i not in match and j not in taken:
            match[i] = native[j]
            taken.add(j)
    rows = [
        {
            "voice": v["voice"],
            "cents": 100.0 * (pitch(match[i], match[i]) - heard),
            "zone": match[i]["word"] == v["word"],
        }
        | ({"kernel": match[i]["kernel"] == v["kernel"]} if "kernel" in v else {})
        for i, (v, heard) in enumerate(known)
        if i in match
    ]
    counts = {"lle": len(lle), "native": len(native), "unknown": len(lle) - len(known)}
    left = {"unmatched": len(known) - len(match), "extra": len(native) - len(match)}
    return counts | left | {"voices": rows}


def summarize(rows: list[dict]) -> str:
    """One line per engine side, with and without unison: how many voices agree."""
    groups: dict[tuple[str, bool], list[dict]] = {}
    unknown = {False: 0, True: 0}
    unmatched = {"default": 0, "fw": 0}
    extra = {"default": 0, "fw": 0}
    for r in rows:
        if "error" in r:
            continue
        unison = bool(r["unison"])
        unknown[unison] += r["fw"]["unknown"]
        for side in ("default", "fw"):
            groups.setdefault((side, unison), []).extend(r[side]["voices"])
            unmatched[side] += r[side]["unmatched"]
            extra[side] += r[side]["extra"]
    out = [f"errors {sum('error' in r for r in rows)} of {len(rows)} rows"]
    for (side, unison), voices in sorted(groups.items()):
        out.append(
            f"{side:7} {'unison' if unison else 'plain':6} voices {len(voices)}"
            f" within_0.02c {sum(abs(v['cents']) <= 0.02 for v in voices)}"
            f" same_zone {sum(v['zone'] for v in voices)}"
            f" over_1c {sum(abs(v['cents']) > 1.0 for v in voices)}"
            f" same_kernel {sum(v.get('kernel', False) for v in voices)}"
            f" of {sum('kernel' in v for v in voices)}"
        )
    out.append(f"words of no zone: plain {unknown[False]}, unison {unknown[True]}")
    out.append(
        f"LLE voices with no native voice: default {unmatched['default']}, fw {unmatched['fw']}"
    )
    out.append(f"native voices with no LLE voice: default {extra['default']}, fw {extra['fw']}")
    return "\n".join(out)


def command(
    binary: Path, lle_dir: Path, sample: str, key: int, velocity: int, msgs: Path
) -> list[str]:
    cmd = [str(binary), "--dir", str(lle_dir), "--ticks", str(TICKS), "--runs", "1"]
    cmd += ["--keep-boot-ports", "--volume", "127", "--sample", sample]
    cmd += ["--note-on", f"{NOTE_TICK}:{key}:{velocity}", "--dump-msgs", str(msgs)]
    for p in probes():
        cmd += ["--probe", p]
    return cmd + lle_tiers.flags()


def image_dir(base: Path, out: Path, program: Path) -> Path:
    """A copy of the image directory `base` (symlinks) with `program` in the EEPROM."""
    (out / "arm").mkdir(parents=True)
    for d in base.iterdir():
        if d.name != "arm":
            (out / d.name).symlink_to(d.resolve())
    for f in (base / "arm").iterdir():
        if f.name != "eeprom.bin":
            (out / "arm" / f.name).symlink_to(f.resolve())
    eeprom = (base / "arm" / "eeprom.bin").read_bytes()
    image = mpe.make_image(eeprom, program.read_bytes(), program.stem)
    (out / "arm" / "eeprom.bin").write_bytes(image)
    return out


def run_case(binary: Path, base: Path, case: dict) -> list[dict]:
    """One row per key of `case`."""
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        lle_dir = image_dir(base, Path(tmp) / "img", Path(case["program"]))
        for k in case["keys"]:
            msgs = Path(tmp) / f"msgs{k['key']}"
            cmd = command(binary, lle_dir, case["sample"], k["key"], k["velocity"], msgs)
            done = subprocess.run(cmd, capture_output=True, text=True, timeout=900, check=False)
            row = {"slug": case["slug"], "stand_in": case["stand_in"], "key": k["key"]}
            if done.returncode != 0:
                row["error"] = done.stderr.strip()[-300:]
            else:
                lle = lle_voices(done.stdout, (msgs / "sy.msgs").read_text())
                row["lle_voices"] = lle
                row["layers"] = [[la["layer"], la["octave"], la["cents"]] for la in k["default"]]
                row["unison"] = max((la["unison"] for la in k["default"]), default=0)
                row["native"] = k
                row["default"] = compare(k["default"], lle, case["zones"])
                row["fw"] = compare(k["fw"], lle, case["zones"])
            rows.append(row)
    return rows


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("cases", type=Path)
    ap.add_argument("lle_dir", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--binary", type=Path, default=Path("target/release/lle_engine_run"))
    ns = ap.parse_args(argv)
    cases = [json.loads(line) for line in ns.cases.read_text().splitlines() if line]
    with cf.ThreadPoolExecutor(ns.jobs) as pool, ns.out.open("w") as out:
        work = [pool.submit(run_case, ns.binary.resolve(), ns.lle_dir, c) for c in cases]
        for n, done in enumerate(cf.as_completed(work), 1):
            for row in done.result():
                out.write(json.dumps(row) + "\n")
            out.flush()
            print(f"{n}/{len(cases)}", flush=True)
    print(summarize([json.loads(line) for line in ns.out.read_text().splitlines()]))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
