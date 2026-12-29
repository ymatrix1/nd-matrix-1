#!/usr/bin/env python3
# ruff: noqa: E501
"""Factory program sweep: engine-path coverage and render health of every `.ns4p` program.

Drives `crates/nord-tools/src/bin/program_sweep.rs` (release build; one JSON line per program:
decoded program, resolved sounds, routing facts, render statistics for the engine defaults and
for `--firmware-all --firmware-routing`), then derives

* which engine paths each program needs (organ model, piano class, synth wave, filter, FX types,
  splits and zones) and how each path is classified (`verified`, `assumed`, `unmodelled`) under
  the defaults and under the firmware-all switch set,
* render outliers (panic, NaN/Inf, silence, clipping, large default-vs-firmware level jumps).

Only derived numbers are written (`docs/research/data/program-sweep.json`,
`docs/research/program-coverage.md`): no audio, no firmware, no sample content.

Usage:
    cargo build --release -p nord-tools --bin program_sweep
    uv run python tools/program_sweep.py --ns4b ".reference/<backup>.ns4b"
    uv run python tools/program_sweep.py --jsonl sweep.jsonl      # reuse a previous run

With `NS4_WAVE_TABLES` set to an OS update file, the binary renders both modes with its tables
(WAVE bank, B3 key weights and wheel law); without it they are not measured.
"""

from __future__ import annotations

import argparse
import datetime
import json
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOC_PATH = ROOT / "docs" / "research" / "program-coverage.md"
JSON_PATH = ROOT / "docs" / "research" / "data" / "program-sweep.json"
SWEEP_BIN = ROOT / "target" / "release" / "program_sweep"

LAYERS = ["organ_a", "organ_b", "piano_a", "piano_b", "synth_a", "synth_b", "synth_c"]
ANALOG_CATEGORIES = ["PURE", "SUB OSC", "SYNC", "SHAPE", "SHAPE SINE", "MULTI", "SUPER", "MISC"]
WAVE_CATEGORIES = ["BELLS/TINES", "ACOUSTIC", "DIGITAL", "ORGAN", "KEYS"]
MOD1 = ["A-PAN", "TREM", "RM", "A-WAH", "WAH", "PUMP"]
MOD2 = ["PHAS", "FLANG", "CHOR", "VIBE", "ENS", "SPIN"]
AMP = ["off", "TWIN", "TWIN II", "JC", "JC II", "SMALL", "VERY SMALL", "TO ROTARY", "LP24", "HP24"]
REVERB = ["SPRING", "BOOTH", "ROOM", "STAGE", "HALL", "CATHEDRAL"]
DELAY_FB = ["none", "ENS", "VIBE", "CHOR", "FLAM", "SPACE"]
PIANO_EXTRA_VOICE = {1, 2, 3, 5, 6}
PIANO_MAIN_ONLY = {4, 7, 14, 15, 16}

# Output-health thresholds (tool conventions, not hardware facts).
CLIP_FRACTION = 1e-3
JUMP_DB = 6.0

# Path classification: key -> (default, firmware-all, basis). `verified` = a firmware-verified
# algorithm runs, `assumed` = engine approximation or legacy model, `unmodelled` = pass-through,
# placeholder or decoded-but-ignored. Basis cites the spec / research note the reading comes from.
V, A, N = "verified", "assumed", "unmodelled"
STATUS: dict[str, tuple[str, str, str]] = {
    "organ.model=B3": (
        V,
        A,
        "organ-engine: B3Wheels default (D225); with the OS file its wheel law, key taper and percussion weights (D1314a); firmware-all forces the Pipe bank (attribution disproved)",
    ),
    "organ.model=Vox": (
        V,
        A,
        "organ-model-paths: Vox bank default (D292); firmware-all resolves to the legacy path",
    ),
    "organ.model=Farfisa": (
        A,
        A,
        "organ-engine: legacy wheels and formants; native processor opt-in (D296)",
    ),
    "organ.model=Pipe1": (
        V,
        V,
        "organ-model-paths: 92-wheel bank VERIFIED, role for the pipes ASSUMED",
    ),
    "organ.model=Pipe2": (
        V,
        V,
        "organ-model-paths: 92-wheel bank VERIFIED, role for the pipes ASSUMED",
    ),
    "organ.model=B3 Bass": (A, A, "organ-engine: legacy float path; firmware stage opt-in"),
    "organ.rotary": (A, A, "organ-engine: engine rotary ASSUMED; firmware Leslie opt-in"),
    "organ.vibrato": (
        A,
        A,
        "organ-engine: B3 runs the firmware scanner with the OS file (D1827); Pipe and Farfisa use the engine scanner",
    ),
    "organ.percussion": (
        V,
        V,
        "organ-engine: firmware envelope and levels, B3 only (D1314a, D1598a, D1898)",
    ),
    "organ.drawbars": (V, A, "organ-engine: Farfisa curve ASSUMED (counted by its model row)"),
    "piano.sample=loaded": (
        V,
        V,
        "piano-engine: .npno stream decode and firmware level law (D23 default)",
    ),
    "piano.sample=missing": (N, N, "no .npno resolved or loadable"),
    "piano.extra_voice=played": (
        V,
        V,
        "piano-extra-voices: classes 1,2,3,5,6 extra voice rule and gain VERIFIED, muted by default since D1486 through the receiver chain (played with --legacy-piano-fx1)",
    ),
    "piano.class=unchecked": (
        A,
        A,
        "piano-sound-load: level law checked on classes 1-7, 14-16 only",
    ),
    "piano.string_res": (
        A,
        A,
        "piano-engine: engine resonator bank by default; firmware String Res voices opt-in",
    ),
    "synth.osc=Analog": (A, A, "synth-engine: per wave, see the synth.analog rows"),
    "synth.osc=Wavetable": (
        V,
        V,
        "synth-engine: firmware WAVE stage and bank from the OS file (D127, D319, D1313), resampling ASSUMED; unmodelled without the file",
    ),
    "synth.osc=Fm": (
        V,
        V,
        "synth-engine: firmware FM stages, Osc Ctrl depth and Unison (D1313a, D1595); resampling and envelope shape ASSUMED",
    ),
    "synth.osc=Sample": (
        V,
        V,
        "synth-engine: firmware pitch, zones, loop and kernels (D1769, D1706a); sample Unison is the engine's",
    ),
    "synth.sample=missing": (N, N, "no .nsmp4 resolved or loadable"),
    "synth.analog=PURE": (
        V,
        V,
        "synth-wave-models: sine, triangle, pulse and noise stages, firmware saw helper (D1304, D1319), rows fitted",
    ),
    "synth.analog=SHAPE": (
        A,
        A,
        "synth-wave-models: waves 2-4 run stages; saw is plain, triangle word fitted",
    ),
    "synth.analog=SUB OSC": (V, V, "synth-wave-models: wave 0 stage; 1, 2 fall back"),
    "synth.analog=SYNC": (
        V,
        V,
        "synth-wave-models: stages, pulse words for waves 4, 5; 0 falls back",
    ),
    "synth.analog=SHAPE SINE": (V, V, "synth-wave-models: stages for waves 0-5, rows fitted"),
    "synth.analog=MULTI": (V, V, "synth-wave-models: stage, words VERIFIED (D81), rows fitted"),
    "synth.analog=SUPER": (V, V, "synth-wave-models: stages, words VERIFIED, rows fitted"),
    "synth.analog=MISC": (V, V, "synth-wave-models: stages for waves 0-2"),
    "synth.envelopes": (
        A,
        A,
        "synth-engine: settled firmware tables (D1314a); time mapping ASSUMED, filter envelope depth off Ladder24 is the engine's (D1712)",
    ),
    "synth.mono": (
        V,
        V,
        "synth-engine: firmware note priority, hold window and glide (D1283, D1706)",
    ),
    "synth.lfo_dest=FilterCutoff": (
        V,
        V,
        "synth-engine: firmware LFO generator and destination law (D1595, D1678a)",
    ),
    "synth.lfo_dest=OscPitch": (
        V,
        V,
        "synth-engine: firmware LFO generator and destination law (D1595, D1678a)",
    ),
    "synth.lfo_dest=OscCtrl": (
        V,
        V,
        "synth-engine: firmware LFO generator and destination law (D1595, D1678a)",
    ),
    "synth.arp": (V, V, "synth-engine: firmware step law, gate and late key (D1668, D1799)"),
    "fx.mod1": (V, V, "effects-and-routing: firmware stages at the firmware call rate (D1314)"),
    "fx.mod2": (V, V, "effects-and-routing: firmware stages, frame rate and unit words (D1467)"),
    "fx.mod2=ENS": (V, V, "effects-and-routing: firmware stage, frame rate (D1467)"),
    "fx.mod2=SPIN": (
        A,
        A,
        "effects-and-routing: firmware stage; organ unit gain not ported (D1305)",
    ),
    "fx.amp": (
        V,
        V,
        "effects-and-routing: firmware drive stage and cabinet with the OS file (D1371), voicing ASSUMED; stand-in without it",
    ),
    "fx.amp=TO ROTARY": (A, A, "effects-and-routing: piano/synth use the engine rotary (D356)"),
    "fx.amp=LP24": (V, V, "effects-and-routing: firmware pair by default (D325)"),
    "fx.amp=HP24": (V, V, "effects-and-routing: firmware pair by default (D325)"),
    "fx.eq": (
        V,
        V,
        "effects-and-routing: firmware tone stack and ARM word laws (D1179a, D1314a); synth units use the piano words",
    ),
    "fx.comp": (
        V,
        V,
        "effects-and-routing: firmware routine, position, call rate and limiter words (D1288, D1588)",
    ),
    "fx.delay": (
        A,
        A,
        "effects-and-routing: firmware time, mix and filter words; engine delay line and Analog model",
    ),
    "fx.delay_fb": (V, V, "effects-and-routing: firmware SPACE, VIBE, ENS and CHOR stages (D1592)"),
    "fx.delay_fb=FLAM": (A, A, "effects-and-routing: engine effect, firmware stage opt-in (D1592)"),
    "fx.reverb": (
        V,
        V,
        "effects-and-routing: firmware reverbs by default (D410), type map VERIFIED",
    ),
    "routing.split": (V, V, "morph-and-zones: splits/zones follow the program by default (D73)"),
    "synth.unison=1": (
        A,
        A,
        "synth-engine: captured stage words with the OS file (D1666), slot mapping ASSUMED; sample Unison in cents",
    ),
    "synth.unison=2": (
        A,
        A,
        "synth-engine: captured stage words with the OS file (D1666), slot mapping ASSUMED; sample Unison in cents",
    ),
    "synth.unison=3": (
        A,
        A,
        "synth-engine: captured stage words with the OS file (D1666), slot mapping ASSUMED; sample Unison in cents",
    ),
    **{
        f"synth.sample.kernel={k}": (
            V,
            V,
            "synth-sample-kernel-rule: kernel by key, zone and tune as the firmware (D46, D1769)",
        )
        for k in range(6)
    },
    **{
        f"synth.filter={m}": (
            V,
            V,
            "synth-engine: firmware stage by default, LP+HP included (D1595); cutoff mapping ASSUMED",
        )
        for m in ("Lp12", "Lp24", "Ladder24", "BandPass", "HighPass")
    },
}


# Judgement calls: rows a reasonable reader rates differently. They feed `readings`.
STRICT_ASSUMED = (
    "synth.osc=Fm",
    "synth.osc=Sample",
    "synth.sample.kernel=",
    "synth.analog=PURE",
    "synth.mono",
    "organ.percussion",
    "organ.model=Pipe",
    "fx.delay_fb",
    "fx.eq",
    "fx.mod2=ENS",
)
LENIENT_VERIFIED = ("organ.vibrato", "synth.envelopes", "synth.unison=")


def status(path: str) -> tuple[str, str, str]:
    """Classification of `path`; unknown paths are reported as assumed with a marker basis."""
    return STATUS.get(path, (A, A, "no classification recorded"))


def layer_masks(rec: dict) -> tuple[int, int]:
    """Scene I / II layer masks (bit i = layer i of [`LAYERS`]) as the program stores them."""
    m = rec["routing"]["exact_masks"]
    return int(m[0]), int(m[1])


def used_layers(rec: dict) -> list[int]:
    """Indices of layers that sound in either scene (section enable AND layer enable)."""
    m1, m2 = layer_masks(rec)
    return [i for i in range(7) if ((m1 | m2) >> i) & 1]


def _name(table: list[str], idx: int) -> str:
    return table[idx] if 0 <= idx < len(table) else f"raw{idx}"


def fx_paths(fx: dict) -> list[str]:
    """Engine paths a layer FX block needs (enabled units only)."""
    out: list[str] = []
    if fx.get("mod1_enabled"):
        out += ["fx.mod1", f"fx.mod1={_name(MOD1, fx['mod1_type_raw'] // 2)}"]
    if fx.get("mod2_enabled"):
        out += ["fx.mod2", f"fx.mod2={_name(MOD2, fx['mod2_type_raw'] // 2)}"]
    if fx.get("amp_enabled"):
        mode = int(fx["amp_type_new"]) & 0xF
        out += ["fx.amp", f"fx.amp={_name(AMP, mode)}"]
    # The engine zeroes the EQ gains while the Amp/EQ section is off (`engine/program_fx.rs`).
    eq_keys = ("eq_treble_db", "eq_mid_db", "eq_bass_db")
    if fx.get("amp_enabled") and any(abs(fx.get(k, 0.0)) > 0.0 for k in eq_keys):
        out.append("fx.eq")
    if fx.get("comp_enabled"):
        out.append("fx.comp")
    if fx.get("delay_enabled"):
        out += ["fx.delay", f"fx.delay.mode={fx['delay_mode']}"]
        if fx["delay_fb_fx_type"] >= 2:
            out += ["fx.delay_fb", f"fx.delay_fb={_name(DELAY_FB, fx['delay_fb_fx_type'] // 2)}"]
    if fx.get("reverb_enabled"):
        # `reverb_type_raw` is the model 0..=5; its variation is bit 8 of `amp_type_new`
        # (`cbin/fx_preset.rs` `reverb_type4`).
        model = fx["reverb_type_raw"]
        type4 = (model << 1) | ((int(fx.get("amp_type_new", 0)) >> 8) & 1)
        out += ["fx.reverb", f"fx.reverb={_name(REVERB, model)}", f"fx.reverb.type={type4}"]
    return out


def _synth_paths(
    s: dict, loaded: bool, has_ref: bool, kernels: list[int] | None = None
) -> list[str]:
    out = [f"synth.osc={s['osc_mode']}"]
    if s["osc_mode"] == "Analog":
        out.append(f"synth.analog={_name(ANALOG_CATEGORIES, s['osc_category'])}")
        out.append(
            f"synth.analog.wave={_name(ANALOG_CATEGORIES, s['osc_category'])}:{s['osc_wave']}"
        )
    elif s["osc_mode"] == "Wavetable":
        out.append(f"synth.wave={_name(WAVE_CATEGORIES, s['osc_category'])}")
    elif s["osc_mode"] == "Sample":
        out.append("synth.sample=loaded" if loaded else "synth.sample=missing")
        out += [f"synth.sample.kernel={k}" for k in kernels or []]
    if s["filter_on"]:
        out.append(f"synth.filter={s['filter_model']}")
    out.append("synth.envelopes")
    if s["unison"]:
        out.append(f"synth.unison={s['unison']}")
    if s["arp_enabled"]:
        out.append("synth.arp")
    if s["mono"]:
        out.append("synth.mono")
    out.append(f"synth.lfo_dest={s['lfo_dest']}")
    return out


def _piano_paths(p: dict, snd: dict, cls: int | None, tag: str) -> list[str]:
    out = [f"piano.category={p['category']}"]
    if snd["loaded"]:
        out.append("piano.sample=loaded")
        if cls is not None:
            out.append(f"piano.class={cls}")
            if cls in PIANO_EXTRA_VOICE:
                out.append("piano.extra_voice=played")
            elif cls not in PIANO_MAIN_ONLY:
                out.append("piano.class=unchecked")
    else:
        out.append("piano.sample=missing")
    if p["string_res"]:
        out.append("piano.string_res")
    return out


def _organ_paths(prog: dict, layer: str) -> list[str]:
    o = prog["organ"]
    model = o["model"] if layer == "a" else o["model_b"]
    bass = prog["organ"].get("b3_bass_a" if layer == "a" else "b3_bass_b", False)
    out = ["organ.model=B3 Bass" if bass else f"organ.model={model}"]
    if o["rotary_enabled"]:
        out += ["organ.rotary", f"organ.rotary_speed={o['rotary_speed']}"]
    vib_on = o["vibrato_on"] if layer == "a" else o["vibrato_on_b"]
    if vib_on:
        out += ["organ.vibrato", f"organ.vibrato_type={o['vibrato_type']}"]
    if o["percussion_on" if layer == "a" else "percussion_on_b"]:
        out.append("organ.percussion")
    out.append("organ.drawbars")
    return out


def program_paths(rec: dict) -> dict[str, list[str]]:
    """Paths needed per used layer, plus program level paths under the key `program`."""
    prog = rec["program"]
    snd = rec["sounds"]
    used = used_layers(rec)
    out: dict[str, list[str]] = {}
    for i in used:
        name = LAYERS[i]
        if name.startswith("organ"):
            out[name] = _organ_paths(prog, name[-1])
        elif name.startswith("piano"):
            sub = "layer_" + name[-1]
            out[name] = _piano_paths(prog["piano"][sub], snd[name], snd.get(name + "_class"), name)
        else:
            sub = "layer_" + name[-1]
            has_ref = snd[name]["ref"]
            out[name] = _synth_paths(
                prog["synth"][sub], snd[name]["loaded"], has_ref, snd.get(name + "_kernels")
            )
    fx_blocks = {
        "organ": (prog["organ"]["fx"], {0, 1}),
        "piano_a": (prog["piano"]["fx_a"], {2}),
        "piano_b": (prog["piano"]["fx_b"], {3}),
        "synth_a": (prog["synth"]["fx_a"], {4}),
        "synth_b": (prog["synth"]["fx_b"], {5}),
        "synth_c": (prog["synth"]["fx_c"], {6}),
    }
    fx: list[str] = []
    for fx_block, owners in fx_blocks.values():
        if owners & set(used):
            fx += fx_paths(fx_block)
    out["fx"] = fx
    g = prog["global"]
    prog_paths = []
    if g["split_enabled"]:
        points = [n for n, on in zip(("low", "mid", "high"), g["split_zone_enabled"]) if on]
        prog_paths += ["routing.split", f"routing.split_points={len(points)}"]
    m1, m2 = layer_masks(rec)
    prog_paths.append(f"routing.scene_ii={'used' if m2 else 'empty'}")
    zones = {rec["routing"]["kb_zone"][i] for i in used}
    for z in sorted(zones):
        prog_paths.append(f"routing.kb_zone={z}")
    if len(zones) > 1 or (zones and next(iter(zones)) != 5):
        prog_paths.append("routing.kb_zone_nondefault")
    prog_paths.append(f"routing.layers_used={len(used)}")
    engines = {n.split("_")[0] for n in (LAYERS[i] for i in used)}
    prog_paths.append("routing.engines=" + ("+".join(sorted(engines)) or "none"))
    out["program"] = prog_paths
    return out


def aggregate(records: list[dict]) -> dict[str, dict[str, int]]:
    """Per path: programs that use it and (layer or FX-unit) occurrences."""
    programs: dict[str, set[int]] = defaultdict(set)
    uses: Counter = Counter()
    for idx, rec in enumerate(records):
        for paths in program_paths(rec).values():
            for p in paths:
                programs[p].add(idx)
                uses[p] += 1
    return {p: {"programs": len(programs[p]), "uses": uses[p]} for p in sorted(programs)}


def render_row(rec: dict) -> dict:
    """Numbers of one program's two renders."""
    out: dict = {"entry": rec["entry"], "rms_delta_db": rec.get("rms_delta_db")}
    for mode in ("default", "firmware"):
        r = rec["renders"][mode]
        if "panic" in r:
            out[mode] = {"panic": r["panic"]}
        else:
            n = max(1, 2 * r["frames"])
            out[mode] = {
                "finite": r["nan"] == 0 and r["inf"] == 0,
                "nan": r["nan"],
                "inf": r["inf"],
                "peak": round(r["peak"], 4),
                "rms": round(r["rms"], 5),
                "clipped": r["clipped"],
                "clip_fraction": round(r["clipped"] / n, 6),
                "silent": r["silent"],
            }
    return out


def outliers(rows: list[dict]) -> dict[str, list[dict]]:
    """Programs that panic, go non-finite, fall silent, clip or jump in level."""
    found: dict[str, list[dict]] = {
        "panic": [],
        "non_finite": [],
        "silent": [],
        "clipping": [],
        "level_jump": [],
    }
    for r in rows:
        for mode in ("default", "firmware"):
            m = r[mode]
            if "panic" in m:
                found["panic"].append({"entry": r["entry"], "mode": mode, "message": m["panic"]})
                continue
            if not m["finite"]:
                found["non_finite"].append(
                    {"entry": r["entry"], "mode": mode, "nan": m["nan"], "inf": m["inf"]}
                )
            if m["silent"]:
                found["silent"].append({"entry": r["entry"], "mode": mode, "peak": m["peak"]})
            if m["clip_fraction"] >= CLIP_FRACTION:
                found["clipping"].append(
                    {
                        "entry": r["entry"],
                        "mode": mode,
                        "peak": m["peak"],
                        "clip_fraction": m["clip_fraction"],
                    }
                )
        d = r["rms_delta_db"]
        if d is not None and abs(d) >= JUMP_DB:
            found["level_jump"].append({"entry": r["entry"], "rms_delta_db": round(d, 2)})
    found["clipping"].sort(key=lambda x: -x["clip_fraction"])
    found["level_jump"].sort(key=lambda x: -abs(x["rms_delta_db"]))
    return found


def level_summary(rows: list[dict]) -> dict:
    """Distribution of the default-vs-firmware RMS difference (dB)."""
    ds = sorted(r["rms_delta_db"] for r in rows if r["rms_delta_db"] is not None)
    if not ds:
        return {}

    def q(p: float) -> float:
        return round(ds[min(len(ds) - 1, int(p * (len(ds) - 1) + 0.5))], 2)

    return {
        "n": len(ds),
        "min": round(ds[0], 2),
        "p10": q(0.1),
        "median": q(0.5),
        "p90": q(0.9),
        "max": round(ds[-1], 2),
        "mean": round(sum(ds) / len(ds), 2),
    }


def classification_table(agg: dict[str, dict[str, int]], n_programs: int) -> list[dict]:
    """Rows for every classified path that occurs, with its status in both configurations."""
    rows = []
    for path, counts in agg.items():
        if path not in STATUS:
            continue
        d, f, basis = STATUS[path]
        rows.append({"path": path, **counts, "default": d, "firmware_all": f, "basis": basis})
    return rows


def status_totals(rows: list[dict]) -> dict[str, dict[str, int]]:
    """Layer/FX-unit occurrences grouped by status for each configuration."""
    out = {"default": Counter(), "firmware_all": Counter()}
    for r in rows:
        out["default"][r["default"]] += r["uses"]
        out["firmware_all"][r["firmware_all"]] += r["uses"]
    return {k: dict(v) for k, v in out.items()}


def readings(rows: list[dict]) -> list[dict]:
    """Default-configuration totals of the table and of the other readings of it."""

    def count(rate=lambda path, s: s, skip=lambda path: False) -> dict[str, int]:
        total = dict.fromkeys((V, A, N), 0)
        for r in rows:
            if not skip(r["path"]):
                total[rate(r["path"], r["default"])] += r["uses"]
        return total

    def strict(path: str, s: str) -> str:
        flam = path == "fx.delay_fb=FLAM"
        return A if s == V and path.startswith(STRICT_ASSUMED) and not flam else s

    def lenient(path: str, s: str) -> str:
        return V if path.startswith(LENIENT_VERIFIED) else s

    def no_file(path: str, s: str) -> str:
        return {"synth.osc=Wavetable": N, "fx.amp": A}.get(path, s)

    def extra_kernel(path: str) -> bool:
        return path.startswith("synth.sample.kernel=") and not path.endswith("=2")

    return [
        {"reading": "Table as above", **count()},
        {"reading": "Judgement-call rows rated assumed (`STRICT_ASSUMED`)", **count(strict)},
        {"reading": "Judgement-call rows rated verified (`LENIENT_VERIFIED`)", **count(lenient)},
        {
            "reading": "Estimate without an OS update file (WAVE unmodelled, amp stand-in)",
            **count(no_file),
        },
        {"reading": "Sample kernel counted once per layer", **count(skip=extra_kernel)},
    ]


def analyze(records: list[dict]) -> dict:
    """Everything the document and the data file report."""
    agg = aggregate(records)
    rows = [render_row(r) for r in records]
    table = classification_table(agg, len(records))
    return {
        "programs": len(records),
        "paths": agg,
        "classification": table,
        "status_totals": status_totals(table),
        "readings": readings(table),
        "renders": rows,
        "outliers": outliers(rows),
        "level_delta_db": level_summary(rows),
    }


def _pct(n: int, total: int) -> str:
    return f"{100.0 * n / total:.0f}%" if total else "-"


def _group(agg: dict[str, dict[str, int]], prefix: str) -> list[tuple[str, dict[str, int]]]:
    return [(p, c) for p, c in agg.items() if p.startswith(prefix)]


def sample_summary(agg: dict[str, dict[str, int]], n: int, frames: int) -> list[str]:
    """Paragraph on the SAMPLES and WAVE layers, derived from `agg` (was hand-written text)."""

    def uses(key: str) -> int:
        return agg.get(key, {}).get("uses", 0)

    def progs(key: str) -> int:
        return agg.get(key, {}).get("programs", 0)

    total = uses("synth.osc=Sample")
    if not total:
        return []
    loaded = uses("synth.sample=loaded")
    reach = [(k, uses(f"synth.sample.kernel={k}")) for k in range(6)]
    every = [k for k, u in reach if u == loaded]
    partial = [(k, u) for k, u in reach if u != loaded]
    text = (
        f"SAMPLE layer kernels ({n} programs, `{frames}` frames): {loaded} of {total} SAMPLES "
        f"layers ({progs('synth.osc=Sample')} programs) load their `.nsmp4`; over the key spans "
        "of their zones the firmware key rule ([synth-sample-kernel-rule]"
        "(synth-sample-kernel-rule.md)) reaches kernels "
        + ", ".join(str(k) for k in every)
        + " in every loaded layer"
    )
    for k, u in partial:
        text += f" and kernel {k} in {u} layers of {progs(f'synth.sample.kernel={k}')} programs"
    text += "."
    if uses("synth.sample.kernel=0") and uses("synth.sample.kernel=1"):
        text += (
            " The ASSUMED ratio rule never picks kernels 0 and 1, so it differs from the firmware "
            "in every SAMPLES program that reaches them."
        )
    waves = sorted(k for k in agg if k.startswith("synth.wave="))
    if waves:
        detail = ", ".join(f"{k.split('=')[1]} {agg[k]['uses']}" for k in waves)
        text += (
            f" The {uses('synth.osc=Wavetable')} WAVE (Wavetable) layers in "
            f"{progs('synth.osc=Wavetable')} programs ({detail}) run the firmware WAVE stage "
            "only with an OS update file."
        )
    return [text, ""]


def markdown(result: dict, meta: dict) -> str:
    """Renders `docs/research/program-coverage.md` from `result` (derived numbers only)."""
    n = result["programs"]
    agg = result["paths"]
    lines = [
        "# Research: factory program coverage and render health",
        "",
        f"- **Checked:** {meta['checked']}",
        f"- **Sources (local, never committed):** the factory restore backup `{meta['backup']}` "
        f"({n} `.ns4p` programs, its `.npno` and `.nsmp4` entries), `{meta['tool']}` driving "
        "`crates/nord-tools/src/bin/program_sweep.rs` (release build), the classification of "
        "paths from `docs/specs/*.md` and `docs/research/*.md` cited per row.",
        f"- **Question:** how much of the factory program space does the emulator cover, which "
        f"engine paths do the {n} programs rely on, and which of them are firmware-verified, "
        "assumed or not modelled; does any program panic, go non-finite, fall silent or clip.",
        "",
        "This is a coverage and risk map, not an audio-quality claim. All numbers are derived "
        "from the decoded programs and from output statistics; no audio, firmware or sample "
        "content is stored.",
        "",
        "## 1. Method",
        "",
        "- Layer used = bit set in the scene I or scene II mask the program stores (section "
        "enable AND layer enable, `ProgramRouting::exact_masks`).",
        f"- Render: `{meta['frames']}` frames at 48 kHz, notes {meta['notes']} (C3, G3, E4, C5) "
        f"velocity {meta['velocity']}, released at frame {meta['hold']}, one engine per render, "
        "release build. The same note set drives every program, so a layer whose key zone "
        "excludes all four notes counts as silent here.",
        "- `default` = engine defaults. `firmware` = `--firmware-all --firmware-routing` "
        "(firmware tone source, filter, strip chain, FX ports, piano level, program routing).",
        f"- Output health: NaN/Inf counted, silent = peak < 1e-4, clipped = |x| >= 1.0; "
        f"clipping is reported at >= {CLIP_FRACTION:.1%} of samples, level jump at >= "
        f"{JUMP_DB:.0f} dB RMS difference.",
        "- Status per path: `verified` = a firmware-verified algorithm runs; `assumed` = engine "
        "approximation or legacy model; `unmodelled` = pass-through, placeholder or decoded and "
        "ignored. The classification is a reading of the cited specs, not a measurement.",
        "",
        "## 2. Engine usage",
        "",
    ]
    eng = _group(agg, "routing.engines=")
    lines += ["| Engine mix | Programs |", "|---|---|"]
    for p, c in sorted(eng, key=lambda x: -x[1]["programs"]):
        lines.append(f"| {p.split('=')[1]} | {c['programs']} ({_pct(c['programs'], n)}) |")
    lines.append("")
    layers = _group(agg, "routing.layers_used=")
    lines += ["| Layers sounding | Programs |", "|---|---|"]
    for p, c in sorted(layers, key=lambda x: int(x[0].split("=")[1])):
        lines.append(f"| {p.split('=')[1]} | {c['programs']} |")
    lines.append("")
    lines += [
        f"Scene II used by {agg.get('routing.scene_ii=used', {}).get('programs', 0)} programs, "
        f"split enabled in {agg.get('routing.split', {}).get('programs', 0)}, non-default key "
        f"zone code on a sounding layer in "
        f"{agg.get('routing.kb_zone_nondefault', {}).get('programs', 0)}.",
        "",
    ]
    lines += ["| Key zone code (sounding layers) | Programs |", "|---|---|"]
    for p, c in _group(agg, "routing.kb_zone="):
        lines.append(f"| {p.split('=')[1]} | {c['programs']} |")
    lines.append("")

    sections = [
        ("3. Organ", "organ.", ["organ.model=", "organ.rotary_speed=", "organ.vibrato_type="]),
        ("4. Piano", "piano.", ["piano.category=", "piano.sample=", "piano.class="]),
        (
            "5. Synth",
            "synth.",
            [
                "synth.osc=",
                "synth.analog=",
                "synth.wave=",
                "synth.sample=",
                "synth.sample.kernel=",
                "synth.filter=",
                "synth.unison=",
                "synth.lfo_dest=",
            ],
        ),
        (
            "6. Effects",
            "fx.",
            [
                "fx.mod1=",
                "fx.mod2=",
                "fx.amp=",
                "fx.delay.mode=",
                "fx.delay_fb=",
                "fx.reverb=",
                "fx.reverb.type=",
            ],
        ),
    ]
    for title, _prefix, groups in sections:
        lines += [f"## {title}", "", "| Path | Programs | Occurrences |", "|---|---|---|"]
        for g in groups:
            for p, c in _group(agg, g):
                lines.append(f"| `{p}` | {c['programs']} | {c['uses']} |")
        flags = [
            k
            for k in agg
            if k
            in (
                "organ.rotary",
                "organ.vibrato",
                "organ.percussion",
                "synth.arp",
                "synth.mono",
                "fx.mod1",
                "fx.mod2",
                "fx.amp",
                "fx.eq",
                "fx.comp",
                "fx.delay",
                "fx.reverb",
                "piano.string_res",
            )
            and k.startswith(_prefix)
        ]
        for k in flags:
            lines.append(f"| `{k}` (enabled) | {agg[k]['programs']} | {agg[k]['uses']} |")
        lines.append("")
        if title.startswith("5."):
            lines += sample_summary(agg, n, meta["frames"])

    lines += [
        "## 7. Verification status of the paths in use",
        "",
        "Uses count a path once per layer or enabled FX unit that needs it; one layer or unit can "
        "appear in several rows (for example `fx.amp` and `fx.amp=LP24`), so the totals below are "
        "classified path uses, not distinct layers. `default` is the engine default, "
        "`firmware-all` is `--firmware-all` (routing aside).",
        "",
        "| Path | Programs | Uses | Default | Firmware-all | Basis |",
        "|---|---|---|---|---|---|",
    ]
    for r in result["classification"]:
        lines.append(
            f"| `{r['path']}` | {r['programs']} | {r['uses']} | {r['default']} | "
            f"{r['firmware_all']} | {r['basis']} |"
        )
    lines += ["", "| Configuration | verified | assumed | unmodelled |", "|---|---|---|---|"]
    for cfg, label in (("default", "default"), ("firmware_all", "firmware-all")):
        t = result["status_totals"][cfg]
        tot = sum(t.values())
        cells = " | ".join(
            f"{t.get(s, 0)} ({_pct(t.get(s, 0), tot)})"
            for s in ("verified", "assumed", "unmodelled")
        )
        lines.append(f"| {label} | {cells} |")
    lines += [
        "",
        "Use-weighted: a path used by two layers counts twice. A `verified` row means the algorithm is firmware-verified, not that "
        "its parameters or the panel mapping are.",
        "",
        "**The totals cover only the paths this sweep tracks, so 0 unmodelled does not mean that "
        "nothing is missing.** By default the engine ignores, for example, the program's GLOBAL "
        "effect flags, the synth layer pan and the pitch stick settings; "
        "[feature-gap-census](feature-gap-census.md) lists the programs that use such features.",
        "",
        "Other readings of the same data (default configuration), re-rated from the same renders "
        "(no run was made without the OS update file):",
        "",
        "| Reading | Verified | Assumed | Unmodelled |",
        "|---|---|---|---|",
    ]
    for r in result["readings"]:
        tot = sum(r[s] for s in (V, A, N))
        cells = " | ".join(f"{r[s]:,} ({_pct(r[s], tot)})" for s in (V, A, N))
        lines.append(f"| {r['reading']} | {cells} |")
    lines += [
        "",
        "## 8. Render health",
        "",
    ]
    rows = result["renders"]
    for mode in ("default", "firmware"):
        ms = [r[mode] for r in rows if "panic" not in r[mode]]
        lines.append(
            f"- `{mode}`: {len(ms)} of {len(rows)} rendered without panic; non-finite "
            f"{sum(1 for m in ms if not m['finite'])}, silent {sum(1 for m in ms if m['silent'])}, "
            f"any clipped sample {sum(1 for m in ms if m['clipped'])}, clipping >= "
            f"{CLIP_FRACTION:.1%}: {sum(1 for m in ms if m['clip_fraction'] >= CLIP_FRACTION)}."
        )
    ld = result["level_delta_db"]
    if ld:
        lines += [
            "",
            f"Level difference firmware minus default (RMS, dB) over {ld['n']} programs: min "
            f"{ld['min']}, p10 {ld['p10']}, median {ld['median']}, p90 {ld['p90']}, max "
            f"{ld['max']}, mean {ld['mean']}.",
        ]
    out = result["outliers"]
    lines += ["", "### Outliers", ""]
    lines.append(
        f"Counts: panic {len(out['panic'])}, non-finite {len(out['non_finite'])}, silent "
        f"{len(out['silent'])}, clipping {len(out['clipping'])}, level jump "
        f"{len(out['level_jump'])}."
    )
    for key, title, cols in (
        ("panic", "Panics", ["entry", "mode", "message"]),
        ("non_finite", "Non-finite output", ["entry", "mode", "nan", "inf"]),
        ("silent", "Silent renders", ["entry", "mode", "peak"]),
        ("clipping", "Clipping (top 30)", ["entry", "mode", "peak", "clip_fraction"]),
        ("level_jump", "Level jumps (top 30)", ["entry", "rms_delta_db"]),
    ):
        items = out[key][:30]
        if not items:
            continue
        lines += ["", f"**{title}**", "", "| " + " | ".join(cols) + " |"]
        lines.append("|" + "---|" * len(cols))
        for it in items:
            lines.append("| " + " | ".join(str(it[c]) for c in cols) + " |")
    lines += ["", "## 9. Implications", ""]
    lines += meta.get("implications", ["(see the data file)"])
    lines += ["", "## 10. Follow-ups", ""]
    lines += meta.get("followups", ["-"])
    lines += [
        "",
        "Data: [data/program-sweep.json](data/program-sweep.json). Reproduce: "
        "`cargo build --release -p nord-tools --bin program_sweep` then "
        '`uv run python tools/program_sweep.py --ns4b ".reference/<backup>.ns4b"`. '
        "Set `NS4_WAVE_TABLES` to an OS update file to measure the table-fed paths "
        "(the dated runs name theirs in section 9).",
        "",
    ]
    return "\n".join(lines)


def preserved_notes(doc: str) -> dict[str, list[str]]:
    """Hand-written text of sections 9 and 10 of an existing doc, so a regeneration keeps it."""
    out: dict[str, list[str]] = {}
    key = None
    for line in doc.splitlines():
        if line.startswith("## 9."):
            key = "implications"
        elif line.startswith("## 10."):
            key = "followups"
        elif key and line.startswith("Data: [data/"):
            key = None
        elif key:
            out.setdefault(key, []).append(line)
    return {k: v[1:-1] if v and not v[0] and not v[-1] else v for k, v in out.items()}


def load_jsonl(path: Path) -> list[dict]:
    """Reads the example's output, one JSON object per line."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


def run_chunked(ns4b: Path, extra: list[str], chunk: int) -> list[dict]:
    """One process per `chunk` programs: each keeps the decoded sounds it loaded in memory."""
    out: list[dict] = []
    while True:
        got = run_sweep_bin(ns4b, [*extra, "--skip", str(len(out)), "--limit", str(chunk)])
        out += got
        if len(got) < chunk:
            return out


def run_sweep_bin(ns4b: Path, extra: list[str]) -> list[dict]:
    """Runs the release binary on `ns4b` and parses its output."""
    exe = SWEEP_BIN.with_suffix(".exe") if sys.platform == "win32" else SWEEP_BIN
    if not exe.exists():
        raise SystemExit(f"missing {exe}: cargo build --release -p nord-tools --bin program_sweep")
    proc = subprocess.run(
        [str(exe), str(ns4b), *extra], capture_output=True, text=True, check=False
    )
    if proc.returncode != 0:
        raise SystemExit(f"program_sweep failed: {proc.stderr.strip()}")
    return [json.loads(line) for line in proc.stdout.splitlines() if line]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--ns4b", type=Path, help="factory backup to render")
    ap.add_argument("--jsonl", type=Path, help="reuse the example output instead of rendering")
    ap.add_argument("--frames", type=int, default=96000, help="frames per render (hold = 3/4)")
    ap.add_argument(
        "--chunk", type=int, default=16, help="programs per process, 0 = all in one (memory)"
    )
    ap.add_argument(
        "--checked",
        default=datetime.date.today().isoformat(),
        help="date written as Checked (default: today)",
    )
    ap.add_argument("--meta", type=Path, help="JSON with checked/backup/implications/followups")
    ap.add_argument("--no-write", action="store_true", help="print a summary only")
    args = ap.parse_args(argv)
    if args.jsonl:
        records = load_jsonl(args.jsonl)
    elif args.ns4b:
        extra = ["--frames", str(args.frames)]
        if args.chunk > 0:
            records = run_chunked(args.ns4b, extra, args.chunk)
        else:
            records = run_sweep_bin(args.ns4b, extra)
    else:
        ap.error("give --ns4b or --jsonl")
    result = analyze(records)
    meta = {
        "checked": args.checked,
        "backup": "Nord Stage 4 Factory Restore RevK v1.66.ns4b",
        "tool": "tools/program_sweep.py",
        "frames": args.frames,
        "notes": "48, 55, 64, 72",
        "velocity": 100,
        "hold": args.frames * 3 // 4,
    }
    if DOC_PATH.exists():
        meta.update(preserved_notes(DOC_PATH.read_text(encoding="utf-8")))
    if args.meta:
        meta.update(json.loads(args.meta.read_text(encoding="utf-8")))
    if args.no_write:
        print(json.dumps({k: result[k] for k in ("programs", "status_totals", "level_delta_db")}))
        return 0
    JSON_PATH.parent.mkdir(parents=True, exist_ok=True)
    JSON_PATH.write_text(
        json.dumps(
            {
                "meta": {
                    k: meta[k] for k in ("checked", "backup", "frames", "notes", "velocity", "hold")
                },
                **result,
            },
            indent=1,
        )
        + "\n",
        encoding="utf-8",
    )
    DOC_PATH.write_text(markdown(result, meta), encoding="utf-8")
    print(f"wrote {DOC_PATH} and {JSON_PATH}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
