#!/usr/bin/env python3
"""Feature gap census: per feature, how many factory programs use something the default render
still assumes or does not model, ranked by programs affected (`audio-remaining.md` row 24).

Reads the decoded programs of a `program_sweep` run (the lines `program_sweep.py --jsonl` takes).
The rules are in `program_gap_voices.py`, `program_gap_synth.py` and `program_gap_fx.py`; they
are a reading of the cited code, not a measurement. Writes counts and rule ids only.

    program_gaps.py --jsonl sweep.jsonl            # rewrites the note and the data file
"""

from __future__ import annotations

import argparse
import json
from datetime import date
from pathlib import Path

from program_gap_fx import FX_RULES
from program_gap_rule import UNMODELLED, Rule
from program_gap_synth import SYNTH_RULES
from program_gap_voices import ORGAN_RULES, PIANO_RULES
from program_sweep import LAYERS, used_layers

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "docs/research/data/feature-gaps.json"
NOTE = ROOT / "docs/research/feature-gap-census.md"
AREAS = {"organ": ORGAN_RULES, "piano": PIANO_RULES, "synth": SYNTH_RULES, "fx": FX_RULES}
# FX block -> (engine kind, layer indices of `program_sweep.LAYERS` that play through it)
FX_BLOCKS = (
    ("organ", "organ", "fx", (0, 1)),
    ("piano", "piano", "fx_a", (2,)),
    ("piano", "piano", "fx_b", (3,)),
    ("synth", "synth", "fx_a", (4,)),
    ("synth", "synth", "fx_b", (5,)),
    ("synth", "synth", "fx_c", (6,)),
)


def synth_perf(perf: dict, i: int) -> dict:
    """What the program's pitch stick switches change on synth layer `i` (default engine: stick
    on, range index 1 = 2 semitones; KB Hold is applied by default, D1678)."""
    if not perf:
        return {"pstick": False}
    return {
        "pstick": not perf["synth_pstick"][i] or perf["synth_range_index"][i] != 1,
    }


def units(rec: dict) -> list[tuple[str, dict]]:
    """`(area, context)` of every sounding layer (scene I or II) and every FX block it uses."""
    prog, snd = rec["program"], rec["sounds"]
    used = used_layers(rec)
    perf = prog["global"].get("performance", {})
    gfx = any(prog["global"].get("global_fx", {}).values())
    out: list[tuple[str, dict]] = []
    for i in used:
        name = LAYERS[i]
        engine, ab = name.split("_")
        if engine == "organ":
            o = prog["organ"]
            b = ab == "b"
            out.append(
                (
                    "organ",
                    {
                        "o": o,
                        "ab": ab,
                        "model": o["model_b" if b else "model"],
                        "bass": o[f"b3_bass_{ab}"],
                        "perc": o["percussion_on_b" if b else "percussion_on"],
                        "vib": o["vibrato_on_b" if b else "vibrato_on"],
                        "pstick": perf.get("organ_pstick", False),
                    },
                )
            )
        elif engine == "piano":
            ctx = {
                "p": prog["piano"][f"layer_{ab}"],
                "loaded": snd[name]["loaded"],
                "cls": snd.get(f"{name}_class"),
                "pstick": perf.get("piano_pstick", [False, False])["ab".index(ab)],
            }
            out.append(("piano", ctx))
        else:
            ctx = {
                "s": prog["synth"][f"layer_{ab}"],
                "loaded": snd[name]["loaded"],
                "sustain": prog["global"]["synth_sustain"]["abc".index(ab)],
                **synth_perf(perf, "abc".index(ab)),
            }
            out.append(("synth", ctx))
    for kind, engine, block, owners in FX_BLOCKS:
        if set(owners) & set(used):
            out.append(("fx", {"f": prog[engine][block], "kind": kind, "global": gfx}))
    return out


def hits(rec: dict, rules: dict[str, tuple[Rule, ...]] = AREAS) -> list[tuple[str, Rule]]:
    """`(area, rule)` for every unit of the program that the rule matches."""
    return [(area, r) for area, ctx in units(rec) for r in rules[area] if r.test(ctx)]


def analyze(records: list[dict]) -> dict:
    """Ranked rules and the number of programs with any gap, overall and per area."""
    programs: dict[str, set[int]] = {}
    uses: dict[str, int] = {}
    with_gap: dict[str, set[int]] = {a: set() for a in AREAS}
    with_unmodelled: dict[str, set[int]] = {a: set() for a in AREAS}
    using: dict[str, set[int]] = {a: set() for a in AREAS}
    for i, rec in enumerate(records):
        for area, _ in units(rec):
            using[area].add(i)
        for area, rule in hits(rec):
            programs.setdefault(rule.key, set()).add(i)
            uses[rule.key] = uses.get(rule.key, 0) + 1
            with_gap[area].add(i)
            if rule.status == UNMODELLED:
                with_unmodelled[area].add(i)
    rows = [
        {
            "key": r.key,
            "area": area,
            "status": r.status,
            "programs": len(programs.get(r.key, ())),
            "uses": uses.get(r.key, 0),
            "label": r.label,
            "optin": r.optin,
            "ref": r.ref,
        }
        for area, rules in AREAS.items()
        for r in rules
    ]
    rows.sort(key=lambda x: (-x["programs"], -x["uses"], x["key"]))
    return {
        "programs": len(records),
        "areas": {
            a: {
                "programs_using": len(using[a]),
                "with_gap": len(with_gap[a]),
                "with_unmodelled": len(with_unmodelled[a]),
            }
            for a in AREAS
        },
        "with_gap": len(set().union(*with_gap.values())),
        "with_unmodelled": len(set().union(*with_unmodelled.values())),
        "rules": rows,
    }


def _table(rows: list[dict]) -> list[str]:
    out = [
        "| # | Feature | Status | Programs | Uses | Opt-in that ports it | Id | Evidence |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for n, r in enumerate(rows, 1):
        optin = f"`{r['optin']}`" if r["optin"] else ""
        out.append(
            f"| {n} | {r['label']} | {r['status']} | {r['programs']} | {r['uses']} | {optin} "
            f"| `{r['key']}` | `{r['ref']}` |"
        )
    return out


def markdown(result: dict, checked: str) -> str:
    """Renders `docs/research/feature-gap-census.md`."""
    n = result["programs"]
    used = [r for r in result["rules"] if r["programs"]]
    unused = [r for r in result["rules"] if not r["programs"]]
    lines = [
        "# Feature gap census of the factory programs",
        "",
        f"- **Checked:** {checked}",
        f"- **Sources (local, never committed):** the decoded {n} programs of the factory backup "
        "(`program_sweep`, release build); the engine code each row cites. Data: "
        "[data/feature-gaps.json](data/feature-gaps.json).",
        "- **Question:** per feature, how many programs use something the default render still "
        "assumes or does not model?",
        "",
        "Generated by `tools/program_gaps.py`; edit the rules, not this file.",
        "",
        "## 1. Short answer",
        "",
        f"- {result['with_gap']} of {n} programs use at least one assumed or unmodelled feature; "
        f"{result['with_unmodelled']} use at least one that has no effect or a stand-in "
        "(`unmodelled`).",
        "",
        "| Area | Programs using it | With a listed feature | With an `unmodelled` one |",
        "|---|---|---|---|",
    ]
    for area, c in result["areas"].items():
        lines.append(
            f"| {area} | {c['programs_using']} | {c['with_gap']} | {c['with_unmodelled']} |"
        )
    lines += [
        "",
        "## 2. Ranking",
        "",
        "`Uses` counts sounding layers or FX blocks. `assumed` = engine approximation, fitted law "
        "or a known departure from the firmware; `unmodelled` = no effect or a stand-in. An "
        "opt-in is a default-off switch that already ports the behaviour (its own limits are in "
        "the cited note).",
        "",
        *_table(used),
        "",
        f"Rules that no factory program hits: {', '.join(f'`{r["key"]}`' for r in unused)}."
        if unused
        else "Every rule is hit by at least one program.",
        "",
        "## 3. Method",
        "",
        "- A layer counts when the program's scene I or scene II mask sounds it; an FX block "
        "counts when one of its layers does.",
        "- Default engine options (`FirmwareOptions::default()`, no `--firmware-all`, "
        "`NS4_WAVE_TABLES` unset, so none of the switches an OS update file turns on). A "
        "feature whose algorithm is the firmware's is not listed, even when a level row or "
        "parameter inside it is fitted.",
        "- A stored setting counts whether or not a controller or pedal is moved (morphs, sustain "
        "pedal, pedal noise).",
        "",
        "## 4. Limits",
        "",
        "- Static reading of the code; no row was rendered or compared with hardware. A count is "
        "how many programs use the feature, not how audible the difference is.",
        "- Not counted: piano de-emphasis (`piano_deemphasis`, needs header byte 0xB5, which the "
        "sweep does not report). Fields the rules do not cover are in "
        "[file-feature-gaps](file-feature-gaps.md).",
        "",
        "## Implications and follow-ups",
        "",
        "- The broad rows (piano release and level slew, velocity on the synth attack, cutoff "
        "mapping, delay line, KB Hold and stick routing) touch the most programs; several already "
        "have an opt-in, so the next step for them is a listening or guard run and a default "
        "decision.",
        "- Rows without an opt-in need new modelling first.",
        "",
        "## Reproduce",
        "",
        "```bash",
        "cargo build --release -p nord-tools --bin program_sweep",
        "# sweep.jsonl: program_sweep over the factory backup (tools/program_sweep.py --help)",
        "PYTHONPATH=tools uv run python tools/program_gaps.py --jsonl sweep.jsonl",
        "```",
        "",
    ]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--jsonl", type=Path, required=True, help="program_sweep output lines")
    ap.add_argument("--data", type=Path, default=DATA)
    ap.add_argument("--doc", type=Path, default=NOTE)
    ap.add_argument("--checked", default=date.today().isoformat())
    ns = ap.parse_args(argv)
    records = [
        json.loads(line)
        for line in ns.jsonl.read_text("utf-8").splitlines()
        if line.startswith("{")
    ]
    if not records:
        ap.error("no program lines in --jsonl")
    result = analyze(records)
    ns.data.write_text(json.dumps(result, indent=1) + "\n", "utf-8")
    ns.doc.write_text(markdown(result, ns.checked), "utf-8")
    print(f"{result['with_gap']}/{result['programs']} programs with a gap -> {ns.doc}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
