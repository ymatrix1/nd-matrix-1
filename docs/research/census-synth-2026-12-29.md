# Synth lane, native against the LLE, rerun of 2026-12-29

- **Checked:** 2026-12-29, `main` at `abb9d22e`, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** the factory bank and OS update named in `AGENTS.md`; `tools/lle_full_census.py`, `lle_census_metrics.py`, `lle_census_variants.py`. Method and oracle limits: [native-vs-lle-full-sound](native-vs-lle-full-sound.md) sections 2 and 3. Oracle: `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`.
- **Set:** the 116 synth-only factory programs and 3 others that sound `SHAPE` saw. 237 oracle runs, none failed; all 119 compare.
- **Data:** [census-synth-2026-12-29.csv](data/census-synth-2026-12-29.csv), [census-synth-2026-12-29-switches.csv](data/census-synth-2026-12-29-switches.csv). Numbers and program names only.
- **Question:** what is left of the synth gap, and which existing switch explains it?

All numbers are `EMPIRICAL`: one run per program, note 60, velocity 100. The LLE is not the instrument.

## 1. Against 2026-12-26

115 synth-only programs that compare in both runs ([census-fwroute-2026-12-26-wave-env.csv](data/census-fwroute-2026-12-26-wave-env.csv), same settings). Score 1 is one limit. Medians are of absolute gaps with effects on.

| | 2026-12-26 | 2026-12-29 |
|---|---:|---:|
| Median score | 2.16 | 1.52 |
| Programs at 1 or under | 10 | 29 |
| Programs at 3 or over | 36 | 10 |
| Programs at 6 or over | 5 | 0 |
| Level dB | 3.9 | 3.3 |
| Colour dB | 5.6 | 3.5 |
| Width dB | 4.8 | 0.7 |
| Tail dB | 2.7 | 1.0 |

Both sides changed between the runs; the change is not attributed to commits. `Dramatic Opening` (14.00 then) reads 1.15, `Glow Chords Whl` 1.45, `Synth Clarinet` 1.17.

## 2. What is left

The CSV's `cause` column classifies each program over 1: the metric furthest from its limit with effects off; where the effects-off render is within limits, the metric furthest in the effects' share. It is not always the furthest metric with effects on. Of all 119 programs (the table of section 1 counts 115), `cause` is level in 42, colour in 40, width in 4 and tail in 2.

Two firmware cutoff switches, each alone, over all 119 (opt-in, both already known):

| Switch | Programs moved | Better | Worse | Score excess removed |
|---|---:|---:|---:|---:|
| `--synth-fw-cutoff` | 94 | 45 | 4 | 46.8 |
| `--synth-fw-filter` | 89 | 38 | 27 | 22.4 |

| Program | Level dB, default / `--synth-fw-cutoff` | Colour dB |
|---|---:|---:|
| ScissorSplit Whl | -17.6 / -1.3 | 11.6 / 2.2 |
| Short Chords | -8.2 / -2.3 | 13.0 / 0.2 |
| Resonant Peaks | 5.0 / 4.8 | 13.0 / 0.6 |
| Swell Saws | 9.5 / 4.9 | 8.7 / 2.0 |
| J3 Soul Lead | -13.6 / -9.9 | 5.6 / 3.4 |

The largest single cause left is therefore the default cutoff path. The switch changes more than the factors per waveform row and filter type fitted to hardware clips: it also replaces the idle-ramp cutoff word and plays the envelope and the LFO in semitones ([synth-fw-cutoff](synth-fw-cutoff.md) s1 and s2), so this run does not say which of these carries the gain. `--synth-fw-cutoff` stays opt-in here: the 17-clip guard fails for it (D1296), and [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md) argues the guard cannot decide it. That is an owner decision.

## 3. Found on the way

| Finding | Where |
|---|---|
| Native osc envelope attack about 7 times too slow; opt-in fix | pull request 2006 |
| `FM Cloud Whl` layer A: `h2 - h1` 23 dB above the LLE with Drive 0 | pull request 2008; not traced |

## Reproduce

```bash
W=/path/outside/the/repository  # holds vendor audio and programs: never inside the checkout
export NS4_WAVE_TABLES=OS-UPDATE-FILE NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1
target/release/lle_census_native BK.ns4b "$W" --ticks 14000 --jobs 1 --event 1500:on:60:100 --event 9500:off:60
python3 - "$W" <<'PY'
import csv, json, sys
index = sys.argv[1] + "/index.jsonl"
saw = {r["program"] for r in csv.DictReader(open("docs/research/data/synth-shape-saw-default.csv"))}
rows = [json.loads(line) for line in open(index)]
keep = [r for r in rows if r.get("engines") == ["synth"] or r.get("slug") in saw]
open(index, "w").write("".join(json.dumps(r) + "\n" for r in keep))
PY
uv run python tools/lle_full_census.py run --work "$W" --lle-dir DIR --backup BK.ns4b --jobs 4
uv run python tools/lle_census_metrics.py measure --work "$W" --out docs/research/data/census-synth-2026-12-29.csv
uv run python tools/lle_census_variants.py --work "$W" --backup BK.ns4b --jobs 1 \
  --only synth-fw-cutoff --only synth-fw-filter --out docs/research/data/census-synth-2026-12-29-switches.csv
```

## Implications

- Deciding `--synth-fw-cutoff` is worth more than any further single-program fix.
- No default changes.

## Follow-ups

- Owner: `--synth-fw-cutoff` against the clip guard.
- Trace `J3 Soul Lead` and `12dB Sweep` (level gaps of 9 dB or more remain with the switch).
- Trace `FM Cloud Whl`.
