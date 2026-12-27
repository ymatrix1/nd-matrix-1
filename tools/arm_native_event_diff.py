#!/usr/bin/env python3
"""Diff of the ARM firmware's derived DSP events against the native engine, per program and layer.

Inputs (both: `{"programs": [{program, layers: {A|B|C: {voice_on_ms, voice_off_ms, gate_edges,
dsp_words?}}}]}` or a bare list of such program objects):

* ARM side: `docs/research/data/arm-dsp-events.json` (`tools/arm_dsp_event_sweep.py merge`).
* Native side: `cargo run --release -p nord-tools --bin native_event_trace -- <backup.ns4b>
  --out f.json`.

Mismatch classes (each counted once per program and layer, ranked by programs affected). A layer
is an arpeggio layer when the native side reports arp mode Up, Down, UpDown, Random or Poly;
otherwise (Off, Gate) it is a held layer. Words are reduced to notes first: the ARM writes two
words for one note of some mono / unison layers, so counts of words are not compared.

| class            | layers | mismatch when                                                    |
|------------------|--------|------------------------------------------------------------------|
| note_set         | held   | the set of note-on pitches differs                               |
| velocity         | held   | one side plays a velocity other than the key's (100), one not    |
| voice_retrigger  | held   | the number of note-on bursts (note-ons within 5 ms) differs      |
| key_off          | held   | the last note-off differs by more than 25 ms, or one side only   |
| arp_key_step     | arp    | the ARM's step at the key press has a pitch native's first lacks |
| arp_notes        | arp    | the step pitches differ at every index shift of -1, 0 and +1     |
| arp_start        | arp    | the first step differs by more than 25 ms, or one side only      |
| step_period      | all    | median step (gate period, or arp step) differs by more than 5 %  |
| gate_duty        | held   | median high fraction of a gate period differs by more than 0.10  |
| note_length      | arp    | median length of a step's notes differs by more than 25 ms       |
| dsp_word_missing | all    | the ARM writes a DSP word the native side has no counterpart for |

Random arpeggios are not compared note by note (no sequence is reproducible): arp mode Random, and
Poly with the stored direction Random (the native side's `arp.direction`).

The ARM arpeggiator starts on the first of the three keys, before the others arrive, so a step
within `BURST_MS` of the key press sees a one-key pool: it is reported as `arp_key_step` and left
out of `arp_notes`. A native Poly voice retriggered on its own note within one frame shows no edge,
so a note the ARM sends again and the previous native step already sounded counts as played. Which
grid step falls first depends on the clock phase at the key press, a harness input, hence the index
shifts; the velocity of arpeggio steps (accents) depends on it too.

Writes the ranked CSV and, with `--md`, the research note. Derived numbers only.

    python tools/arm_native_event_diff.py --arm docs/research/data/arm-dsp-events.json \
        --native target/native-events.json --md docs/research/arm-native-event-diff.md
"""

from __future__ import annotations

import argparse
import csv
import json
import statistics
import sys
from dataclasses import dataclass
from pathlib import Path

BURST_MS = 5.0  # ASSUMED: note-ons of one chord land within one ARM tick (about 1 ms); 5 ms margin
PERIOD_TOL = 0.05  # ASSUMED: 5 % of a step; the ARM tick jitter is below 1 %
DUTY_TOL = 0.10  # ASSUMED: one eighth of a step is 0.125, so 0.10 flags a one-eighth difference
KEY_OFF_TOL_MS = 25.0  # ASSUMED: one ARM event poll interval is below this
START_TOL_MS = 25.0  # ASSUMED: as KEY_OFF_TOL_MS
CLASSES = (
    "note_set",
    "velocity",
    "voice_retrigger",
    "key_off",
    "arp_key_step",
    "arp_notes",
    "arp_start",
    "step_period",
    "gate_duty",
    "note_length",
    "dsp_word_missing",
)
KEY_VELOCITY = 100  # the sweep's key velocity, both sides
KEY_BYTE = 0xE2  # VERIFIED (`synth-strip-path.md` s6): the ARM's velocity byte at velocity 100
CSV_COLUMNS = (
    "rank",
    "class",
    "class_programs",
    "program",
    "layer",
    "arm_value",
    "native_value",
    "detail",
)
ARP_MODES = ("Up", "Down", "UpDown", "Random", "Poly")
# EMPIRICAL (`docs/research/synth-arp-patterns.md` s8.4): the program direction names are ns4names'
RANDOM_DIRECTION = 3
TAGS = {
    "note_set": "VERIFIED (note bytes)",
    "velocity": "VERIFIED (velocity byte at 100)",
    "voice_retrigger": "VERIFIED (event counts)",
    "arp_key_step": "VERIFIED (note bytes); the one-key pool is a harness input",
    "arp_notes": "VERIFIED (note bytes); one step of index shift allowed",
    "arp_start": "EMPIRICAL (the harness restarts the clock at the key, ASSUMED phase)",
    "note_length": "EMPIRICAL (25 ms tolerance ASSUMED)",
    "step_period": "EMPIRICAL (5 % tolerance ASSUMED)",
    "gate_duty": "EMPIRICAL (0.10 tolerance ASSUMED)",
    "key_off": "EMPIRICAL (25 ms tolerance ASSUMED)",
    "dsp_word_missing": "VERIFIED (word list)",
}


@dataclass(frozen=True)
class Mismatch:
    cls: str
    program: str
    layer: str
    arm: str
    native: str
    detail: str
    magnitude: float


def norm_name(name: str) -> str:
    """Basename without `.ns4p`, lower case."""
    base = name.replace("\\", "/").rsplit("/", 1)[-1]
    return base.removesuffix(".ns4p").strip().lower()


def load_programs(path: Path) -> dict[str, dict]:
    """Programs of a JSON file keyed by normalised name; entries without layers are skipped."""
    data = json.loads(path.read_text(encoding="utf-8"))
    items = data["programs"] if isinstance(data, dict) else data
    return {norm_name(p["program"]): p for p in items if "layers" in p}


def bursts(times: list[float]) -> list[float]:
    """Start time of every group of events closer than `BURST_MS` to the previous one."""
    out: list[float] = []
    last = 0.0
    for t in sorted(times):
        if not out or t - last > BURST_MS:
            out.append(t)
        last = t
    return out


def state_changes(edges: list[dict]) -> list[tuple[float, int]]:
    """`(t_ms, 0|1)` of every change of the gate level.

    The ARM writes each level to two words of a layer in the same ms (VERIFIED,
    `arm-dsp-event-sweep.md`), so a repeated level is one edge.
    """
    out: list[tuple[float, int]] = []
    for t, v in sorted((e["t_ms"], 1 if e["value"] >= 0.5 else 0) for e in edges):
        if not out or out[-1][1] != v:
            out.append((t, v))
    return out


def gate_cycles(edges: list[dict], until: float | None) -> tuple[list[float], list[float]]:
    """(rise-to-rise periods, high fractions) of the gate edges before `until` ms."""
    ev = state_changes(edges)
    if until is not None:
        ev = [e for e in ev if e[0] < until]
    rises = [t for t, v in ev if v == 1]
    periods: list[float] = []
    duties: list[float] = []
    for a, b in zip(rises, rises[1:]):
        falls = [t for t, v in ev if v == 0 and a < t < b]
        periods.append(b - a)
        if falls:
            duties.append((falls[0] - a) / (b - a))
    return periods, duties


def fmt(x: float | None) -> str:
    return "none" if x is None else f"{x:.1f}"


def median(xs: list[float]) -> float | None:
    return statistics.median(xs) if xs else None


def active(layer: dict) -> bool:
    return bool(layer.get("voice_on_ms") or layer.get("gate_edges") or layer.get("dsp_words"))


def release_time(layer: dict) -> float | None:
    """Time of the last note-off that ends a note for good.

    A note-off with a note-on within `BURST_MS` is a mono voice taken over by the next note.
    """
    ons = layer.get("voice_on_ms", [])
    offs = [
        u for u in layer.get("voice_off_ms", []) if not any(abs(t - u) <= BURST_MS for t in ons)
    ]
    return max(offs) if offs else None


def same_steps(a: list, n: list, shift: int, poly: bool = False) -> int | None:
    """First ARM step index whose pitches differ from native step `index + shift`, or `None`.

    A step the ARM plays at the key press (within `BURST_MS`) is left to `arp_key_step`. With
    `poly`, a note missing from the native step counts when the previous native step had it.
    """
    for k, (t, x) in enumerate(a):
        j = k + shift
        if not 0 <= j < len(n) or (k == 0 and (t <= BURST_MS or x < n[j][1])):
            continue
        y = n[j][1]
        held = poly and j > 0 and y < x and x - y <= n[j - 1][1]
        if x != y and not held:
            return k
    return None


def arp_steps(layer: dict) -> list[tuple[float, frozenset[int]]]:
    """`(start ms, pitches)` of every step: note-ons within `BURST_MS` are one step."""
    out: list[tuple[float, set[int]]] = []
    last = 0.0
    for t, note in sorted(zip(layer.get("voice_on_ms", []), layer.get("voice_on_note", []))):
        if not out or t - last > BURST_MS:
            out.append((t, set()))
        out[-1][1].add(note)
        last = t
    return [(t, frozenset(n)) for t, n in out]


def note_lengths(layer: dict) -> list[float]:
    """On-to-off time of every note that ends before the last note-off (the key release)."""
    offs = sorted(zip(layer.get("voice_off_ms", []), layer.get("voice_off_note", [])))
    release = offs[-1][0] if offs else None
    out = []
    for t, note in zip(layer.get("voice_on_ms", []), layer.get("voice_on_note", [])):
        end = next((u for u, n in offs if n == note and u > t), None)
        if end is not None and release is not None and end < release - BURST_MS:
            out.append(end - t)
    return out


def compare_layer(
    program: str, name: str, arm: dict, nat: dict, native_words: set[str]
) -> list[Mismatch]:
    """Mismatches of one layer."""
    out: list[Mismatch] = []

    def add(cls: str, a: object, n: object, detail: str, mag: float) -> None:
        out.append(Mismatch(cls, program, name, str(a), str(n), detail, mag))

    mode = nat.get("arp_mode", "Off")
    a_last = release_time(arm)
    n_last = release_time(nat)
    if mode in ARP_MODES:
        compare_arp(mode, arm, nat, add)
    else:
        a_vel = sorted({v for v in arm.get("voice_on_vel", []) if v != KEY_BYTE})
        n_vel = sorted({v for v in nat.get("voice_on_vel", []) if v != KEY_VELOCITY})
        if arm.get("voice_on_vel") and nat.get("voice_on_vel") and bool(a_vel) != bool(n_vel):
            add("velocity", a_vel, n_vel, "velocities other than the key's", 1.0)
        a_set, n_set = set(arm.get("voice_on_note", [])), set(nat.get("voice_on_note", []))
        if a_set != n_set:
            add("note_set", sorted(a_set), sorted(n_set), "note-on pitches", len(a_set ^ n_set))
        a_b, n_b = bursts(arm.get("voice_on_ms", [])), bursts(nat.get("voice_on_ms", []))
        if len(a_b) != len(n_b):
            add("voice_retrigger", len(a_b), len(n_b), "note-on bursts", abs(len(a_b) - len(n_b)))
        if (a_last is None) != (n_last is None):
            add("key_off", a_last, n_last, "note-off on one side only", 1.0)
        elif a_last is not None and abs(a_last - n_last) > KEY_OFF_TOL_MS:
            add("key_off", fmt(a_last), fmt(n_last), "last note-off ms", abs(a_last - n_last))
        # the gate keeps running after the release, so the whole window counts
        a_p, a_d = gate_cycles(arm.get("gate_edges", []), None)
        n_p, n_d = gate_cycles(nat.get("gate_edges", []), None)
        compare_periods(median(a_p), median(n_p), "gate", add)
        da, dn = median(a_d), median(n_d)
        if da is not None and dn is not None and abs(da - dn) > DUTY_TOL:
            add("gate_duty", f"{da:.3f}", f"{dn:.3f}", "high fraction of a period", abs(da - dn))
    missing = sorted(set(arm.get("dsp_words", [])) - native_words - set(nat.get("dsp_words", [])))
    if missing:
        add(
            "dsp_word_missing",
            ";".join(missing),
            "",
            f"{len(missing)} word(s)",
            float(len(missing)),
        )
    return out


def compare_periods(pa: float | None, pn: float | None, what: str, add) -> None:  # noqa: ANN001
    """`step_period` of the gate or arp step; one missing side counts only for gates."""
    if pa is not None and pn is not None:
        if abs(pa - pn) > PERIOD_TOL * pa:
            add("step_period", f"{pa:.1f}", f"{pn:.1f}", f"{what} period ms", abs(pa - pn) / pa)
    elif what == "gate" and (pa is not None or pn is not None):
        add("step_period", fmt(pa), fmt(pn), "gate cycles on one side only", 1.0)


def compare_arp(mode: str, arm: dict, nat: dict, add) -> None:  # noqa: ANN001
    """The arpeggio classes: notes per step index, start, step period and note length."""
    a, n = arp_steps(arm), arp_steps(nat)
    if bool(a) != bool(n):
        add("arp_start", fmt(a[0][0] if a else None), fmt(n[0][0] if n else None), "one side", 1e4)
        return
    if not a:
        return
    if abs(a[0][0] - n[0][0]) > START_TOL_MS:
        add("arp_start", fmt(a[0][0]), fmt(n[0][0]), "first step ms", abs(a[0][0] - n[0][0]))
    random = mode == "Random" or nat.get("arp", {}).get("direction") == RANDOM_DIRECTION
    if not random:
        x, y = a[0][1], n[0][1]
        if a[0][0] <= BURST_MS and not x <= y:
            add("arp_key_step", sorted(x), sorted(y), "step at the key press", len(x - y))
        poly = mode == "Poly"
        first = same_steps(a, n, 0, poly)
        if first is not None and same_steps(a, n, -1, poly) is not None:
            if same_steps(a, n, 1, poly) is not None:
                x, y = a[first][1], n[first][1] if first < len(n) else frozenset()
                add("arp_notes", sorted(x), sorted(y), f"step {first}", len(x ^ y))
    pa = median([v[0] - u[0] for u, v in zip(a, a[1:])])
    pn = median([v[0] - u[0] for u, v in zip(n, n[1:])])
    compare_periods(pa, pn, "arp step", add)
    la, ln = median(note_lengths(arm)), median(note_lengths(nat))
    if la is not None and ln is not None and abs(la - ln) > KEY_OFF_TOL_MS:
        add("note_length", fmt(la), fmt(ln), "median note ms", abs(la - ln))


def diff(
    arm: dict[str, dict], native: dict[str, dict], native_words: set[str]
) -> tuple[list[Mismatch], dict]:
    """All mismatches plus coverage (`compared`, `arm_only`, `native_only`)."""
    found: list[Mismatch] = []
    compared = 0
    for key, a in sorted(arm.items()):
        n = native.get(key)
        if n is None:
            continue
        compared += 1
        for layer in ("A", "B", "C"):
            if layer not in a["layers"]:
                continue  # the ARM run did not measure this layer
            al, nl = a["layers"][layer], n["layers"].get(layer, {})
            if active(al) or active(nl):
                found += compare_layer(a["program"], layer, al, nl, native_words)
    cover = {
        "compared": compared,
        "arm_only": sorted(set(arm) - set(native)),
        "native_only": len(set(native) - set(arm)),
    }
    return found, cover


def rank(found: list[Mismatch]) -> list[tuple[str, int, int]]:
    """`(class, programs affected, layers affected)` sorted by programs, then layers."""
    rows = []
    for cls in CLASSES:
        hits = [m for m in found if m.cls == cls]
        rows.append((cls, len({m.program for m in hits}), len(hits)))
    return sorted(rows, key=lambda r: (-r[1], -r[2], CLASSES.index(r[0])))


def write_csv(path: Path, found: list[Mismatch], ranking: list[tuple[str, int, int]]) -> None:
    """Mismatch rows ordered by class rank, then magnitude."""
    order = {c: i + 1 for i, (c, _, _) in enumerate(ranking)}
    progs = {c: p for c, p, _ in ranking}
    rows = sorted(found, key=lambda m: (order[m.cls], -m.magnitude, m.program, m.layer))
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(CSV_COLUMNS)
        for m in rows:
            w.writerow(
                [order[m.cls], m.cls, progs[m.cls], m.program, m.layer, m.arm, m.native, m.detail]
            )


def render_md(
    ranking: list[tuple[str, int, int]],
    cover: dict,
    found: list[Mismatch],
    checked: str,
    arm_src: str,
    native_src: str,
    note: str = "",
) -> str:
    """The research note (Checked, Sources, Question, findings, Implications, Follow-ups)."""
    lines = [
        "# ARM vs native DSP event diff",
        "",
        f"Checked: {checked}",
        "",
        "Sources:",
        f"- ARM events: `{arm_src}` (derived DSP events of the firmware).",
        f"- Native events: `{native_src}` (`native_event_trace` bin of `nord-tools`).",
        "- Diff: `tools/arm_native_event_diff.py`; ranked rows in "
        "`docs/research/data/arm-native-event-diff.csv`.",
        "",
        "Question: which factory programs make the firmware send different note / gate events than "
        "the native engine for the same keys (60, 64, 67, velocity 100, held 1.0 s, released at "
        "0.7 s, 120 BPM)?",
        "",
        f"Programs compared: {cover['compared']} "
        f"(ARM programs without a native run: {len(cover['arm_only'])}).",
    ]
    if note:
        lines += ["", note]
    lines += [
        "",
        "## Classes by programs affected",
        "",
        "| Rank | Class | Programs | Layers | Tag |",
        "|---|---|---|---|---|",
    ]
    for i, (cls, p, n) in enumerate(ranking, 1):
        lines.append(f"| {i} | `{cls}` | {p} | {n} | {TAGS[cls]} |")
    lines += [
        "",
        "## Largest mismatch per class",
        "",
        "| Class | Program | Layer | ARM | Native | Detail |",
        "|---|---|---|---|---|---|",
    ]
    for cls, p, _ in ranking:
        if p:
            m = max((x for x in found if x.cls == cls), key=lambda x: x.magnitude)
            lines.append(
                f"| `{cls}` | {m.program} | {m.layer} | {m.arm} | {m.native} | {m.detail} |"
            )
    lines += [
        "",
        "## Implications",
        "",
        "- Classes at the top affect the most programs; fix them first, one PR per class.",
        "- Tolerances are tooling choices (`ASSUMED`); counts are exact.",
        "- Rows come from derived events only, so a class can hide another cause (for example a "
        "`note_set` hit from a key split).",
        "",
        "## Follow-ups",
        "",
        "- Causes and open items: [arm-native-event-diff-causes](arm-native-event-diff-causes.md).",
        "- Add a native counterpart per `dsp_word_missing` word, or document why none is needed.",
        "",
    ]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Diff ARM DSP events against native events.")
    ap.add_argument("--arm", type=Path, default=Path("docs/research/data/arm-dsp-events.json"))
    ap.add_argument("--native", type=Path, required=True)
    ap.add_argument(
        "--csv", type=Path, default=Path("docs/research/data/arm-native-event-diff.csv")
    )
    ap.add_argument("--md", type=Path, default=None, help="write the research note here")
    ap.add_argument("--checked", default="", help="date line of the note")
    ap.add_argument("--note", default="", help="extra paragraph for the note (scope caveats)")
    ap.add_argument("--native-words", type=Path, default=None, help="one native DSP word per line")
    args = ap.parse_args(argv)
    for p in (args.arm, args.native):
        if not p.exists():
            print(f"error: {p} not found", file=sys.stderr)
            return 1
    words = (
        set(args.native_words.read_text(encoding="utf-8").split()) if args.native_words else set()
    )
    found, cover = diff(load_programs(args.arm), load_programs(args.native), words)
    ranking = rank(found)
    write_csv(args.csv, found, ranking)
    if args.md:
        args.md.write_text(
            render_md(
                ranking,
                cover,
                found,
                args.checked,
                args.arm.as_posix(),
                args.native.name,
                args.note,
            ),
            encoding="utf-8",
        )
    for cls, p, n in ranking:
        print(f"{cls:18} programs={p:4} layers={n:4}")
    print(f"compared {cover['compared']} programs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
