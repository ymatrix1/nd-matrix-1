# Factory A:35, A:36, A:29 and A:17 against the LLE: a cause per difference (issues 1236, 1237, 940)

- **Checked:** 2026-12-26, `main` at `02bccf3c`, OS v1.66, release build, `NS4_WAVE_TABLES` set on the native side.
- **Sources (local, never committed):** factory bank; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `lle_census_native`, `lle_engine_run` (firmware routing). No video or recording was used.
- **Numbers:** [data/w14-bug-programs.csv](data/w14-bug-programs.csv) (608 rows, derived only).
- **Question:** what makes each of the four reported programs differ from the firmware on current `main`, layer by layer?

Every number is **EMPIRICAL**: one deterministic run each. The LLE is not the instrument.

## 1. Answer

| Program | Cause of the difference | Closed by | State on `main` |
|---|---|---|---|
| A:35 `M Lead Pad Split` | Pad about 8 dB too loud and lead about 4 dB too quiet (12 dB of balance), pad too open and mono | `oracle-rows`, `filter-drive`, `fw-cutoff`, `stage-unison` | opt-in |
| A:36 `Aeon Pad Whl` | All three layers too open ("saw wave"), mono, the two analog saw layers too loud; FM layer wrong spectrum | the same plus `fw-fm`, `stage3`, `fw-lfo-gen` | opt-in |
| A:29 `Boxxx` | Kick not on the beat: the first arpeggio step is late, and the hat pattern runs one step late, so the hats miss the kick grid | `arp-step-law` (kick) plus a pattern fix not on `main` (section 4) | opt-in, and one unfixed defect |
| A:17 `Dual Gates` | Dark, mono, LFO sweep wrong; gate pattern one step late | `fw-cutoff`, `lfo-unipolar`, `fw-lfo-gen`, `stage-unison`, plus a gate fix not on `main` | opt-in, and one defect on the default path |

Switch names are `--synth-<name>`; `oracle-rows` is `--synth-p oracle-rows`. `all` below is `stage-unison unison-weights unison-sync fw-cutoff fw-fm filter-drive stage3 lfo-unipolar fw-lfo-gen oracle-rows`. `unison-weights` and `unison-sync` change nothing on these four programs.

## 2. Method

- One note at velocity 100, effects off, notes 36, 48, 60 and 72, held 0.33 s (`short`).
- A:29 and A:17 also held 2.85 s (`long`, notes 43 and 48) so the arpeggiator and gate steps.
- Each layer alone as well as the whole program. The other layers were switched off with `ProgramDecoded::to_cbin_file_like`, which rewrites an unedited program byte for byte (checked on the four). The helper was a throwaway binary and is not committed.
- Leave one switch out of `all`, per layer, to show which switch each result needs.
- **Level** is native minus LLE minus 10.7 dB, the census median ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 7). The scale is **ASSUMED**; what matters is that layers agree with each other.

## 3. A:35 and A:36, per layer

Means over the notes that sound. Colour and width gaps in dB.

| Layer | Colour, default | Colour, `all` | Width gap, default | Width gap, `all` | Level, default | Level, `all` |
|---|---:|---:|---:|---:|---|---|
| A:35 A (SuperSaw pad, LP12) | 9.0 | 0.3 | 19.7 | 0.2 | +4.8..+6.4 | -2.1 |
| A:35 B (saw lead, Ladder24) | 4.0 | 0.6 | 0 | 0 | -6.8..-6.2 | -2.1..-2.0 |
| A:36 A (saw, LP12, drive) | 6.3 | 0.1 | 21.8 | 0.2 | +3.3..+12.7 | -2.2..-2.0 |
| A:36 B (FM) | 20.3 | 0.5 | 15.1 | 0.1 | +6.2..+21.7 | -2.4..-1.8 |
| A:36 C (SuperSaw) | 6.3 | 0.4 | 19.1 | 0.1 | +4.9..+7.6 | -2.2..-2.1 |

With `all`, five layers of two programs sit at the same level offset within 0.6 dB.

What each switch is needed for (value with only that switch removed from `all`):

| Removed | Effect |
|---|---|
| `fw-cutoff` | colour 7.9 (A:35 A), 3.6 (A:35 B), 7.4 (A:36 A), 5.7 (A:36 C) |
| `stage-unison` | width gap back to 19 to 22 dB on the three unison analog layers |
| `oracle-rows` | the saw and SuperSaw layers are 7.5 to 8 dB louder (+5.3..+6.0) against the Ladder and FM layers |
| `filter-drive` | A:35 B -6.5..-6.4 dB; A:36 A -4.7..-4.3 dB |
| `fw-fm` | A:36 B colour 11.6, width 15.1 |
| `stage3` | A:36 B colour 16.7 |
| `fw-lfo-gen` | A:36 B colour 21.8 |

**The FM layer.** Its LFO points at Osc Ctrl. With the LFO amount at 0, `fw-fm` alone matches at colour 0.0. With the LFO on, the default LFO starts at the other end of its swing and the colour gap is 24 dB; `fw-lfo-gen` gives 0.6 dB. The effective Osc Ctrl of the LLE at note-on equals the knob minus half the LFO amount (sweep of 21 knob positions, best 3.5 of 10, colour 1.1).

## 4. A:29 and A:17, rhythm and tone

Correlation of the 5 ms level envelope with the LLE over 2.85 s (1 = same rhythm). Note 43 / note 48.

| State | A:29 | A:17 | A:29 colour | A:17 colour |
|---|---|---|---|---|
| default | -0.07 / -0.05 | 0.41 / 0.35 | 3.2 / 3.6 | 2.9 / 3.0 |
| `arp-step-law` | 0.76 / 0.76 | 0.41 / 0.35 | 3.5 / 3.8 | 2.9 / 3.0 |
| `all` | -0.03 / -0.02 | 0.61 / 0.67 | 2.5 / 2.7 | 0.8 / 0.7 |
| `all` + `arp-step-law` | 0.84 / 0.85 | 0.61 / 0.67 | 2.5 / 2.6 | 0.8 / 0.7 |
| test patch of section 4.2 | 0.94 (step law) | 0.67 / 0.64 | 3.5 | 3.2 / 2.4 |
| `all` + step law + test patch | 0.91 / 0.91 | 0.89 / 0.91 | 2.5 / 2.6 | 0.8 / 1.3 |

### 4.1 First step (`Boxxx` kick)

Default: the kick layer's first hit is at 0.606 s and the hat layer's at 0.200 s. The LLE has 0.542 s and 0.270 s: it plays on a grid that runs without keys ([arp-start-phase](https://github.com/ymatrix1/nd-matrix-1/pull/1568), PR 1568). `--synth-arp-step-law` puts the kick at 0.544 s.

### 4.2 Pattern and gate position are one step late (new)

| Program | Path | Best shift of native against LLE | Correlation unshifted / shifted |
|---|---|---:|---|
| A:29 layer C (hats) | arpeggio pattern, step law | -135 ms (one step) | 0.31 / 0.99 |
| F `Moving Chords` | arpeggio pattern, step law | -185 ms (one step) | -0.23 / 0.79 |
| F `Synth Engine` | arpeggio pattern, step law | -195 ms (one step) | -0.07 / 0.67 |
| A:17 | gate pattern, default | -130 ms (one step) | 0.27 / 0.74 |

The LLE plays pattern position `p` at grid point `p`, position 0 at time 0. The engine plays it at grid point `p + 1`: its first boundary is one step after the start and takes position 0. A layer without a pattern does not show it, so in `Boxxx` the hats fall between the kicks' grid. PR 1568 had left `Moving Chords` and `Synth Engine` open as "another position of their Pattern".

Test patch, applied only for this measurement and reverted:

```diff
 // synth/arp.rs, tick_arpeggiator, before `if count == 0`
+if self.arp_step_law && !self.perf.kb_sync && self.arp_sample_counter == 0.0 {
+    self.pattern_rest(); // the grid point at time 0 takes the first position
+}
 // synth/perf.rs, tick_gate, before `gate_counter += inv_fs`
+if self.perf.gate_counter == 0.0 {
+    self.perf.cur_len = self.step_len();
+}
```

| Test patch result | Without | With |
|---|---:|---:|
| `Boxxx` layer C | 0.20 | 0.91 |
| `Boxxx` whole | 0.76 | 0.94 |
| `Moving Chords` | 0.10 | 0.87 |
| `Synth Engine` | 0.17 | 0.70 |

Not fixed here: PR 1568 changes `arp.rs` and `perf.rs`. A real fix needs a "grid started" flag in place of the float test. Not checked: whether the firmware counts the position from power-on or from the program load (the harness cannot tell them apart), KB Sync on, and Master Clock stop and start. For A:17 alone the shift moves the gates against the LFO, which restarts on a program load (D1426); it is not a shift between layers.

### 4.3 Tone

| Layer | Finding |
|---|---|
| A:29 C (noise hats) | `fw-cutoff` takes colour from 8.2 to 1.5 and level from +6.0 to +1.4 |
| A:29 A (kick) | The LLE kick peaks at 42 Hz (hardware clip 41 Hz, [boxxx-synth-level-decomposition](boxxx-synth-level-decomposition.md)); native 36 Hz with or without the switches. **Not explained** |
| A:29 A against C, level | LLE: kick 6 dB over the hats (RMS). Native default 3 dB, `all` 11 dB. The kick is not too quiet against the hats in the LLE with `all` |
| A:29 B | Level -11 to +6 dB depending on note and switches, colour 4 to 13. **Not explained** |
| A:17 A and B | `fw-cutoff` (layer A colour 8.8 without it), `lfo-unipolar` (layer B 9.0 without), `fw-lfo-gen` (layer B 9.3 without), `stage-unison` (mean width gap 13 to 14 dB without it) |

The LLE now sounds the `Boxxx` kick; older notes that call the LLE synth lane silent are out of date for this path.

## 5. Why no default changed

| Switch | Blocker |
|---|---|
| `fw-fm`, `filter-drive`, `stage3`, `lfo-unipolar` | PR 1595 makes them the default; not repeated here |
| `fw-cutoff` | Kept off by the owner's decision on PR 1589 and 1595 |
| `stage-unison`, `fw-lfo-gen`, `oracle-rows`, `arp-step-law` | A flip edits `render_opts.rs` and `synth/mod.rs`, which open PRs change. Each also needs its own 384 program sweep. `oracle-rows` made hardware clips worse ([factory-a35-a36 note in PR 1485](https://github.com/ymatrix1/nd-matrix-1/pull/1485)); those clips are not available here |

## 6. Reproduce

`list.txt` holds the four entry names `Program/Bank A/{M Lead Pad Split,Aeon Pad Whl,Boxxx,Dual Gates}.ns4p`.

```bash
export NS4_WAVE_TABLES=OS-CONTAINER
# whole programs, note 60, default: both sides
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file list.txt
# a switch set: native only, judged against the oracle renders of W
target/release/lle_census_native BK.ns4b W-all --ticks 14000 --only-file list.txt \
  --event 1500:on:60:100 --event 9500:off:60 \
  --synth-stage-unison --synth-unison-weights --synth-unison-sync --synth-fw-cutoff --synth-fw-fm \
  --synth-filter-drive --synth-stage3 --synth-lfo-unipolar --synth-fw-lfo-gen --synth-p oracle-rows
```

Other notes and the long hold use the same two programs with other `--event` and `--ticks` values (`72000`, off at `70000`); the oracle side is `run_oracle` of `lle_full_census.py` with the matching script.

## Implications

- The reports of 1236 and 1237 are explained: with ten existing switches every layer of both programs matches the firmware to 0.1 to 0.6 dB of colour.
- 940 is half explained by switches. The other half is a sequencer position defect.
- Flipping the set would close most of the gap; four of the ten are already in PR 1595.

## Follow-ups

- Fix section 4.2 after PR 1568 (bean `ns4-p3gt`).
- Sweep and decide the remaining flips (bean `ns4-k7qd`).
- Kick pitch 36 against 42 Hz, and `Boxxx` layer B (bean `ns4-p3gt`).
- Side finding: `ns4 convert x.json --to-ns4p` does not keep `kb_zone`, `synth_sustain` and other stored fields of the source program. Not investigated.
