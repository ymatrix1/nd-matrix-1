# Default flips waiting for the 17-clip check

- **Checked:** 2026-12-24.
- **Sources:** [D1314](../decisions/D1314-ported-switches-with-a-firmware-check-on-by-default.md), [D1314a](../decisions/D1314a-every-verified-switch-is-the-default.md), [D1314b](../decisions/D1314b-the-remaining-verified-ports-are-the-default.md); `program_sweep` over the 384 factory programs; `tools/synth_validate.py`.
- **Question:** which defaults changed without a 17-clip run, and how does the owner check them locally?

The owner waived the 17-clip guard for these flips and validates them in batches on the local machine (relayed by the coordinating session, 2026-12-24). Each flip pull request adds its rows here.

## Commands

The clips, the lesson video and the factory backup exist only on the owner's machine. `M` is the merge commit of the pull request under test; its first parent is the build without the flips.

```bash
M=$(git log origin/main --merges --grep "pull request #1314 " -1 --format=%H)
```

```bash
git worktree add ../ns4-before "$M^1"
```

```bash
git worktree add ../ns4-after "$M"
```

Set absolute paths, because the run starts from two directories:

```bash
export VIDEO=/abs/PartA.webm BACKUP=/abs/factory.ns4b AG=/abs/ag-wavs OUT=/abs/guard
```

```bash
for side in before after; do (cd ../ns4-$side && cargo build --release -p nord-core -p nord-tools --bin ns4 --bin ag_synth && uv run python tools/synth_validate.py run --video "$VIDEO" --backup "$BACKUP" --ag-dir "$AG" --workdir "$OUT/$side" --variants strip+st+tbl --out "$OUT/$side.json"); done
```

The guard score is the mean of variant `strip+st+tbl`, lower is better. To find which switch moves a clip, render the `after` build again with its opt-out, one `--extra` per flag:

```bash
(cd ../ns4-after && uv run python tools/synth_validate.py run --video "$VIDEO" --backup "$BACKUP" --ag-dir "$AG" --workdir "$OUT/one" --variants strip+st+tbl --extra=--legacy-synth-unison-weights --out "$OUT/one.json")
```

`--extra` reaches only the Part A clips (`ns4`). The `ag_*` clips come from `ag_synth`, which takes no `--legacy-*` flag: compare them between the two builds.

## 384-program sweep, pull request 1314

Measured on `cea241c5` against its `main` base `16bfdf1c`, v1.66 OS tables, one render per program. Per switch deltas were not measured, except where a row names a program.

| Comparison | Changed | abs dRMS median / p90 / max (dB) | > 0.5 dB | > 1 dB | New clipping |
|---|---:|---|---:|---:|---|
| `main` to all flips | 384 | 0.22 / 1.64 / 4.65 | 122 | 67 | Bank B/Studio Keys 1 (2 clamped frames) |
| `main` to all flips with every opt-out | 0 | 0 | 0 | 0 | none |

## Flips

| PR | What changes | Opt-out | Known in the sweep | 17 clips |
|---|---|---|---|---|
| 1314 | Mod 1 / Mod 2 call rate | `--legacy-mod-call-rate` | not measured alone | pending (owner, local) |
| 1314 | Delay feedback filter rate | `--legacy-delay-fb-rate` | not measured alone | pending (owner, local) |
| 1314 | Synth Amp EQ 4-frame routine | `--legacy-eq-unit-calls` | not measured alone | pending (owner, local) |
| 1314 | Synth glide law | `--legacy-glide-law` | not measured alone | pending (owner, local) |
| 1314 | Arp accent law | `--legacy-arp-accent-law` | not measured alone | pending (owner, local) |
| 1314 | Fixed Osc Ctrl on WAVE / PURE pulses | `--legacy-fixed-osc-ctrl` | not measured alone | pending (owner, local) |
| 1314 | Vox key queue | `--legacy-vox-key-queue` | not measured alone | pending (owner, local) |
| 1314 | Synth sustain pedal | `--legacy-synth-sustain-pedal` | the sweep holds no pedal | pending (owner, local) |
| 1314 | Compressor Fast words | `--legacy-compressor-response` | 14 factory programs set Fast | pending (owner, local) |
| 1314 | Ping-pong matrix on a digital delay | `--legacy-delay-ping-pong` | Bank F/Synth Clarinet starts to clip | pending (owner, local) |
| 1314 | PUMP clock word | `--legacy-pump-clock-law` | not measured alone | pending (owner, local) |
| 1314 | Delay swing divisions | `--legacy-delay-swing` | not measured alone | pending (owner, local) |
| 1314 | Amp EQ and compressor at the DSP frame rate | `--legacy-eq-comp-rate` | not measured alone | pending (owner, local) |
| 1314 | Mod 1 rate Morph | `--legacy-mod1-rate-morph` | not measured alone | pending (owner, local) |
| 1314 | B3 percussion dry gain | `--b3-percussion-gain off` (and the envelope) | not measured alone | pending (owner, local) |
| 1314 | B3 percussion envelope and levels | `--b3-percussion-envelope off` | not measured alone | pending (owner, local) |
| 1314 | Vox vibrato from the Vox type | `--vox-vibrato-program off` | not measured alone | pending (owner, local) |
| 1314 | Unison loudness of one voice | `--legacy-synth-unison-weights` | on an earlier head it moved `lead_crunch`, `phat_3osc`, `leaky_stabs` | pending (owner, local) |
| 1314 | Settled envelope rate tables | `--legacy-synth-settled-rates` | on the clips it moved `sweep_12db` | pending (owner, local) |
| 1314 | Cutoff knob words | `--legacy-synth-knob-words` | not measured alone | pending (owner, local) |
| 1314 | Arpeggiator RANGE law | `--legacy-synth-arp-range-law` | not measured alone | pending (owner, local) |
| 1314 | Amp EQ words from the ARM laws | `--legacy-eq-word-laws` | not measured alone | pending (owner, local) |
| 1314 | Spring reverb colour words | `--legacy-spring-color` | not measured alone | pending (owner, local) |
| 1314 | B3 percussion key weights | `--b3-percussion-weights off` | not measured alone | pending (owner, local) |
| 1314 | Organ Octave Shift limit | `--legacy-organ-octave-limit` | not measured alone | pending (owner, local) |
| 1314 | Piano Octave Shift limit | `--legacy-piano-octave-limit` | not measured alone | pending (owner, local) |
| 1314 | `Pipe2` wave | `--legacy-pipe2-wave` | not measured alone | pending (owner, local) |
| 1314 | `.npno` stream edges | `--legacy-piano-stream-edges` | Bank C/Samba Mk II clips 2 samples | pending (owner, local) |
| 1314 | Firmware Osc Ctrl law | `--legacy-synth-fw-osc-ctrl` | Allround Lead moves 3 dB or more | pending (owner, local) |
| 1314 | Osc Env velocity on Osc Ctrl | `--legacy-synth-osc-ctrl-env-velocity` | not measured alone | pending (owner, local) |
| 1314 | Mono priority Off returns by press order | `--legacy-synth-mono-return-law` | not measured alone | pending (owner, local) |
| 1314 | Sample tail filter | `--legacy-sample-deemphasis` | not measured alone | pending (owner, local) |
| 1314 | Compressor second detector | `--legacy-compressor-limiter` | Bank B/Solo n Walk B3 gains 1 clamped frame | pending (owner, local) |
| 1314 | Flanger and Vibe variation words | `--legacy-mod2-variation-words` | not measured alone | pending (owner, local) |
| 1314 | A-PAN and TREM follow the Master Clock | `--legacy-mod1-clock` | not measured alone | pending (owner, local) |

## Implications

The defaults above rest on firmware, ARM, oracle or LLE checks, not on a hardware recording of the merged build.

## Follow-ups

- Run the commands above and replace each `pending` with the result.
- A clip that gets worse is traced to its switch with `--extra`, then compared against the LLE. No constant is tuned to a clip.
