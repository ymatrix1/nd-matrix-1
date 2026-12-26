# One scoring tool: hardware pairs, factory census, sweep, clip alarm

- **Checked:** 2026-12-26, OS v1.66.
- **Sources (local, never committed):** factory bank and OS v1.66 chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6; hardware pairs in a local directory.
- **Question:** can one command replace the separate census and sweep runs used for scoring, and rerun quickly after a default flip?

`tools/score.py` (modules `tools/score_*.py`, tests `tools/tests/test_score*.py`).

## 1. Tiers, in priority order

| Tier | Input | Compared | In the score |
|---|---|---|---|
| `hw` | `--pairs DIR` | core against a hardware recording; a pre-rendered LLE WAV too when the pair names one | yes |
| `factory` | `--lle-dir DIR --backup BK` | core against LLE, one note per factory program | yes |
| `sweep` | `--sweep --backup BK` | `program_sweep` health; level moves against `--sweep-baseline` | no |
| `clips` | `--clips result.json` | `synth_validate.py` scores of the 17 clips against [guard_17_states.json](data/guard_17_states.json) state `b` | no, alarm only |

`--clips` does not render: run `synth_validate.py` as in [guard-17-states](guard-17-states.md) first.

## 2. One metric set

| Metric | Definition | Limit (score 1) |
|---|---|---:|
| level | held RMS gap, minus the median of the set (the absolute gain is unknown) | 3 dB |
| colour | mean absolute third-octave gap, loudness removed | 4 dB |
| tail | release RMS under the held level | 10 dB |
| width | side over mid | 10 dB |

- Definitions and limits are those of `lle_census_audio.py` and `lle_census_metrics.py`, imported. A factory row equals the census CSV row (**ASSUMED** limits, as there).
- Score of a row: its largest gap over the limit. `excess`: sum over metrics of `max(gap / limit - 1, 0)`.
- Hardware rows: median level per side (`core`, `lle`). A mono recording has no width. No release in the clip: no tail.

## 3. Hardware pairs

The directory is read recursively for `*.pair.json`; paths are relative to it.

```json
{"program": "p.ns4p", "audio": "hw.mp3", "events": "notes.json",
 "start_s": 0.5, "window_s": [0.0, 4.0], "flags": ["--cc", "1:127@0"],
 "backup": "other.ns4b", "lle": "lle.wav"}
```

- `program`, `audio`, `events` are required. `events` is the `ns4 render-patch --events` JSON. Audio is anything `ffmpeg` reads.
- `start_s`: time of the events' zero in the recording. Without it the first onsets are aligned (first sample within 40 dB of the peak, **ASSUMED**).
- Rows are named by a content hash. The local names are written to `pair-names-K-of-N.json` in the output directory only.
- Nothing third party goes in the repository: no audio, names or links.

## 4. Speed

- LLE renders are cached in `~/.cache/nd-matrix-score/lle` (`--cache`), keyed by the content of the harness binary, chip images, `NS4_LLE_*` switches, run options, sound files and program. A second work directory, shard or branch reuses them.
- A change that alters the `lle_engine_run` binary or the program bytes renders those runs again.
- The factory core side is rendered again only when its binary, the backup, the wave tables, `--core-flag` or the program list changed.
- Core renders, oracle runs, pairs and sweep processes run `--jobs` at a time (default: all cores). Core renders and sweep processes are lowered to what fits in `MemAvailable` (4 and 7 GB each), and a killed one runs again alone.

### Timings

**EMPIRICAL**, one run each: 4 cores, 15 GB, no swap, SHARC tier `uop`, 2026-12-26. Before means the scripts as they were on `main`.

| Run | Before | `score.py` |
|---|---:|---:|
| Factory, first 16 programs, cold (32 oracle runs) | 134 s (`lle_full_census.py run` + `measure`) | 133 s |
| Same, nothing changed, same work directory | not timed | 0.4 s |
| Same, new work directory | 134 s | 12 s |
| Same, after a core default flip | not timed | 12 s (32 of 32 LLE cached) |
| Sweep, 384 programs | killed for memory (one process) | 591 s with 1 job, 312 s with 2 |
| Factory 384 + sweep, cold, `--shard 1/2` then `2/2` | | 1870 s + 2131 s (764 oracle runs, 3330 s of it) |
| `merge` of the two | | 0.3 s |
| Factory 384 + sweep, every LLE render cached | | 831 s (core 430 s, sweep 396 s, oracle 2 s) |

- The 16 rows equal the `lle_census_metrics.py measure` rows field by field. The two-shard merge equals the single run on all 384 factory rows and the sweep.
- Cold runs gain nothing: the oracle is the cost. The gain is every run after the first.
- A core default flip (`synth_velocity_fw`, temporary) left the `lle_engine_run` binary byte-identical. A change to code the harness links renders everything again.
- `lle_full_census.py` also reuses its oracle renders, but only inside one work directory, and only after `index.jsonl` is removed by hand to render the core again.
- `lle_census_native --jobs 4` was killed for memory on this machine (64 programs).

## 5. Run

```bash
cargo build --release -p nord-core --bin ns4 -p nord-tools \
    --bin lle_census_native --bin lle_engine_run --bin program_sweep
export NS4_WAVE_TABLES="<OS v1.66 update .exe>"
uv run python tools/score.py run --out OUT --backup BK.ns4b --pairs PAIRS --lle-dir DIR --sweep
# split over N sessions, then join the shard files
uv run python tools/score.py run ... --shard 2/4
uv run python tools/score.py merge OUT/shard-*.json --out OUT
```

- `--core-flag=--synth-stage3` (repeatable, with `=`) scores an opt-in on the factory core side.
- `merge` recomputes medians, ranks and totals over all rows. It refuses missing or repeated shards, different tier sets and different core or oracle builds (`--partial` allows gaps).
- Exit code 1: a panic or non-finite sweep render, a failed pair or a failed oracle run.
- `OUT` and the cache hold vendor-derived audio: keep them out of the repository (D20, D128).

## Implications

- The census and sweep numbers come from one command; `lle_full_census.py`, `lle_census_metrics.py` and `program_sweep.py` are unchanged and still imported or run by it.
- Census follow-up tools (ablation, taps, per-effect splits) are diagnosis, not scoring, and stay.

## Follow-ups

- Render the 17 clips from the tool once the running census session has finished with its files.
- LLE renders of hardware-pair programs (today: a pre-rendered WAV).
