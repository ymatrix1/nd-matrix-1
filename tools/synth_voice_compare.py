"""Stage-level comparison of one factory synth layer: native engine against the LLE voice record.

The program is reduced to the one layer under test (other layers, organ, piano, filter, delay,
reverb and arp off, amp envelope flat), so the LLE record `DM(0xC1F89 + 0x36 c)` (oscillator stage
before layer gain, envelope and pan) and the native render differ by one constant gain: the
`native - LLE` level column must be the same for every program. Pitch, third-octave shape and the
left / right balance are compared directly. Evidence: `docs/research/fm-wave-lle-compare.md`.

    cargo build --release -p nord-core --bin ns4 -p nord-tools --bin lle_engine_run
    uv run --with numpy python tools/synth_voice_compare.py --images target/img \
        --eeprom target/oled/eeprom.bin --programs target/progs/p --work target/voice \
        --os-exe "UPDATE.exe" "Synth Clarinet:a" "Gravity Whl:a:unison=0"

`images` is an LLE image directory (`docs/research/golden-audio.md`), `programs` a directory of
`.ns4p` files extracted from the factory backup. Nothing it reads or writes may be committed.
"""

from __future__ import annotations

import argparse
import json
import os
import struct
import subprocess
import sys
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_tiers

STAGE_RATE = 86_804.6875  # VERIFIED: 4 stage samples per pass, fm-banks-1-2.md s1
RECORD_WORDS = 9  # channel, then the eight record words (`NS4_VOICE_DUMP`)
CRC_AT, CRC_FROM = 24, 44  # CBIN CRC32, checked by `test_patch_keeps_the_crc_valid`
NOTE_ON_TICK = 1500
TICK_HZ = 24_000


def patch_bytes(original: bytes, plain: bytes, edited: bytes) -> bytes:
    """`original` with the bits that differ between `plain` and `edited`, CRC recomputed.

    `plain` and `edited` are two JSON re-encodings (not lossless by themselves), so only their
    difference is carried over to the factory bytes.
    """
    out = bytearray(o ^ p ^ e for o, p, e in zip(original, plain, edited, strict=True))
    struct.pack_into("<I", out, CRC_AT, zlib.crc32(bytes(out[CRC_FROM:])))
    return bytes(out)


def reduce_program(doc: dict, layer: str, overrides: dict) -> dict:
    """The decoded program with only synth layer `layer` sounding, unshaped."""
    doc = json.loads(json.dumps(doc))
    # The file stores which sections play (`section_enable_*`, bit 0 = Synth); the scene masks are
    # derived from them and the layer switches, so the Synth section has to be on.
    doc["global"].update(section_enable_i=1, section_enable_ii=1, split_enabled=False)
    # the LLE record is taken before the master stage, so the native render must not pass through it
    doc["global"]["master_compressor"] = 0.0
    for name in ("organ", "piano"):
        for key in ("layer_a_enabled", "layer_b_enabled"):
            if key in doc[name]:
                doc[name][key] = False
        # the layer levels too: `render-patch` can still sound a layer that is switched off
        for key in ("layer_a_level", "layer_b_level"):
            if key in doc[name]:
                doc[name][key] = 0.0
        for key in ("layer_a", "layer_b"):
            if isinstance(doc[name].get(key), dict):
                doc[name][key].update(enabled=False, level=0.0)
    for name in "abc":
        synth = doc["synth"]
        synth[f"layer_{name}"]["enabled"] = name == layer
        if name != layer:
            synth[f"layer_{name}"]["level"] = 0.0
        for key in ("delay_enabled", "reverb_enabled", "mod1_enabled", "mod2_enabled"):
            synth[f"fx_{name}"][key] = False
        synth[f"fx_{name}"]["amp_enabled"] = False
        synth[f"fx_{name}"]["comp_enabled"] = False
    target = doc["synth"][f"layer_{layer}"]
    target.update(
        filter_on=False, arp_enabled=False, level=1.0, octave=0, pitch_coarse_semi=0, amp_velocity=0
    )
    # the decay knob at its top (45 s) is the sustain position: the native amp envelope stays flat
    target.update(env_attack_ms=0.5, env_decay_ms=45_000.0)
    target["knobs"]["amp"].update(attack=0, decay=127)
    target.update(overrides)
    return doc


def records_to_stereo(raw: bytes) -> list[list[float]]:
    """`[left, right]` stage-rate samples of a voice dump, channels of one pass summed."""
    left: list[float] = []
    right: list[float] = []
    last = 8
    for off in range(0, len(raw) - len(raw) % (4 * RECORD_WORDS), 4 * RECORD_WORDS):
        channel = struct.unpack_from("<I", raw, off)[0]
        words = struct.unpack_from("<8f", raw, off + 4)
        if channel <= last:
            left.extend([0.0] * 4)
            right.extend([0.0] * 4)
        last = channel
        for k in range(4):
            left[k - 4] += words[2 * k]
            right[k - 4] += words[2 * k + 1]
    return [left, right]


def band_levels(x, rate: float):
    """Third-octave band powers (mean square) from 100 Hz to 16 kHz of signal `x`."""
    import numpy as np

    x = np.asarray(x, dtype=np.float64)
    window = np.hanning(len(x))
    spectrum = np.abs(np.fft.rfft(x * window)) ** 2 * 2.0 / (len(x) * np.sum(window**2))
    freq = np.fft.rfftfreq(len(x), 1.0 / rate)
    centres = 100.0 * 2.0 ** (np.arange(23) / 3.0)
    edge = 2.0 ** (1.0 / 6.0)
    return np.array(
        [spectrum[(freq >= c / edge) & (freq < c * edge)].sum() for c in centres]
    )  # fmt: skip


def shape_error_db(native, lle, floor_db: float = 40.0) -> float:
    """Mean absolute band difference after removing each signal's total level.

    Only bands within `floor_db` of the loudest LLE band count.
    """
    import numpy as np

    n = 10.0 * np.log10(native / native.sum() + 1e-20)
    m = 10.0 * np.log10(lle / lle.sum() + 1e-20)
    keep = m > m.max() - floor_db
    return float(np.mean(np.abs(n[keep] - m[keep])))


def peak_hz(x, rate: float) -> float:
    """Frequency of the strongest spectral line, parabolic interpolation."""
    import numpy as np

    x = np.asarray(x, dtype=np.float64)
    mag = np.abs(np.fft.rfft(x * np.hanning(len(x)), 8 * len(x)))
    i = int(np.argmax(mag[1:-1])) + 1
    a, b, c = np.log(mag[i - 1 : i + 2] + 1e-20)
    delta = 0.5 * (a - c) / (a - 2 * b + c) if a - 2 * b + c else 0.0
    return float((i + delta) * rate / (8 * len(x)))


def width(sig) -> float:
    """RMS of `left - right` over the RMS of `left`: 0 for a mono signal."""
    import numpy as np

    a, b = (np.asarray(v, dtype=np.float64) for v in sig)
    return float(np.sqrt(np.mean((a - b) ** 2) / (np.mean(a**2) + 1e-20)))


def db(x) -> float:
    import numpy as np

    x = np.asarray(x, dtype=np.float64)
    return float(10.0 * np.log10(np.mean(x * x) + 1e-20))


def read_wav(path: Path):
    """`(rate, [left, right])` of the 32 bit float WAV `ns4 render-patch` writes."""
    import numpy as np

    raw = path.read_bytes()
    if raw[:4] != b"RIFF" or raw[8:12] != b"WAVE":
        raise ValueError(f"{path}: not a WAV file")
    at, fmt, data = 12, None, None
    while at + 8 <= len(raw):
        tag, size = struct.unpack_from("<4sI", raw, at)
        if tag == b"fmt ":
            fmt = struct.unpack_from("<HHI", raw, at + 8)
        elif tag == b"data":
            data = raw[at + 8 : at + 8 + size]
        at += 8 + size + (size & 1)
    if fmt is None or data is None or fmt[0] != 3:
        raise ValueError(f"{path}: want 32 bit float")
    samples = np.frombuffer(data, "<f4").astype(np.float64).reshape(-1, fmt[1])
    return fmt[2], [samples[:, 0], samples[:, -1]]


def run(cmd: list[str], **env) -> str:
    done = subprocess.run(cmd, capture_output=True, text=True, env={**os.environ, **env})
    if done.returncode:
        raise RuntimeError(f"{cmd[0]}: {done.stderr[-2000:]}")
    return done.stdout


def variant(args, name: str, layer: str, overrides: dict, out: Path) -> Path:
    original = (args.programs / f"{name}.ns4p").read_bytes()
    doc_path = out / "doc.json"
    run([args.ns4, "convert", str(args.programs / f"{name}.ns4p"), "--to-json", str(doc_path)])
    doc = json.loads(doc_path.read_text())
    encoded = []
    for tag, d in (("plain", doc), ("edit", reduce_program(doc, layer, overrides))):
        (out / f"{tag}.json").write_text(json.dumps(d))
        run([args.ns4, "convert", str(out / f"{tag}.json"), "--to-ns4p", str(out / f"{tag}.ns4p")])
        encoded.append((out / f"{tag}.ns4p").read_bytes())
    path = out / "variant.ns4p"
    path.write_bytes(patch_bytes(original, *encoded))
    return path


def compare(args, spec: str) -> dict:
    name, layer, *rest = spec.split(":")
    overrides = {k: json.loads(v) for k, v in (r.split("=", 1) for r in rest)}
    out = args.work / spec.replace(" ", "_").replace(":", "-").replace("=", "-")
    images = out / "img"
    (images / "arm").mkdir(parents=True, exist_ok=True)
    for sub in args.images.iterdir():
        if sub.name != "arm" and not (images / sub.name).exists():
            (images / sub.name).symlink_to(sub.resolve())
    for f in (args.images / "arm").iterdir():
        if f.name != "eeprom.bin" and not (images / "arm" / f.name).exists():
            (images / "arm" / f.name).symlink_to(f.resolve())
    program = variant(args, name, layer, overrides, out)
    tools = Path(__file__).resolve().parent
    run([sys.executable, str(tools / "make_program_eeprom.py"), str(args.eeprom),
         str(program), str(images / "arm" / "eeprom.bin")])  # fmt: skip
    for old in out.glob("voice.dump.*"):
        old.unlink()
    run(
        [args.lle, "--dir", str(images), "--ticks", str(args.ticks), "--runs", "1",
         "--note-on", f"{NOTE_ON_TICK}:{args.note}:100", "--keep-boot-ports", "--volume", "127",
         "--master-clock", "--synth-tap", *lle_tiers.flags()],
        NS4_LLE_SY_LAYERS="1", NS4_VOICE_DUMP=str((out / "voice.dump").resolve()),
    )  # fmt: skip
    dumps = [records_to_stereo(p.read_bytes()) for p in sorted(out.glob("voice.dump.*"))]
    lle = max(dumps, key=lambda d: sum(v * v for v in d[0]), default=[[], []])
    seconds = (args.ticks - NOTE_ON_TICK) / TICK_HZ
    frames = int((seconds + 0.1) * 48_000)
    wav = out / "native.wav"
    cmd = [args.ns4, "render-patch", str(program), "--note", str(args.note), "--velocity", "100"]
    cmd += ["--frames", str(frames), "--hold", str(frames), "--wav", str(wav), "--synth-fw-fm"]
    if args.os_exe:
        cmd += ["--synth-wave-tables", str(args.os_exe)]
    run(cmd + args.native_flag)
    rate, native = read_wav(wav)
    # Window: from 50 ms after the first non-zero sample, the same duration on both sides.
    skip = 0.05
    starts = []
    for sig, r in ((native, rate), (lle, STAGE_RATE)):
        first = next((i for i, (a, b) in enumerate(zip(*sig)) if a or b), None)
        if first is None:
            return {"spec": spec, "error": "silent " + ("native" if r == rate else "LLE")}
        starts.append(first)
    length = min(len(native[0]) / rate - starts[0] / rate,
                 len(lle[0]) / STAGE_RATE - starts[1] / STAGE_RATE) - skip  # fmt: skip
    cut = []
    for sig, r, first in ((native, rate, starts[0]), (lle, STAGE_RATE, starts[1])):
        a = first + int(skip * r)
        cut.append([sig[0][a : a + int(length * r)], sig[1][a : a + int(length * r)]])
    n, m = cut
    shape = [shape_error_db(band_levels(n[k], rate), band_levels(m[k], STAGE_RATE)) for k in (0, 1)]
    return {
        "spec": spec,
        "seconds": round(length, 3),
        "lle_db": [round(db(m[0]), 2), round(db(m[1]), 2)],
        "native_db": [round(db(n[0]), 2), round(db(n[1]), 2)],
        "gain_db": [round(db(n[0]) - db(m[0]), 2), round(db(n[1]) - db(m[1]), 2)],
        "shape_db": [round(v, 2) for v in shape],
        "width": [round(width(n), 3), round(width(m), 3)],
        "peak_hz": [round(peak_hz(n[0], rate), 2), round(peak_hz(m[0], STAGE_RATE), 2)],
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("specs", nargs="+", help="PROGRAM:LAYER[:field=json]...")
    ap.add_argument("--images", type=Path, required=True)
    ap.add_argument("--eeprom", type=Path, required=True)
    ap.add_argument("--programs", type=Path, required=True)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--os-exe", type=Path)
    ap.add_argument("--ns4", default="target/release/ns4")
    ap.add_argument("--lle", default="target/release/lle_engine_run")
    ap.add_argument("--note", type=int, default=60)
    ap.add_argument("--ticks", type=int, default=24_000)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--native-flag", action="append", default=[])
    args = ap.parse_args(argv)

    def one(spec: str) -> dict:
        try:
            return compare(args, spec)
        except Exception as e:  # report and go on with the other layers
            return {"spec": spec, "error": str(e)[-300:]}

    with ThreadPoolExecutor(args.jobs) as pool:
        for row in pool.map(one, args.specs):
            print(json.dumps(row), flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
