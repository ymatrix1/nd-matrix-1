# ARM vs native event diff: causes

Checked: 2026-12-26.

## Sources

- [arm-native-event-diff](arm-native-event-diff.md) (generated), [data/arm-native-event-diff.csv](data/arm-native-event-diff.csv).
- `data/arm-dsp-events.json` and `data/native-dsp-events.json`: 384 programs, keys 60, 64, 67.
- `data/arm-dsp-events-split.json` and `data/native-dsp-events-split.json`: the 48 split programs, keys 36, 60, 84.
- Runs of `tools/arm_dsp_event_sweep.py` (ARM v1.66) and `native_event_trace`; local inputs only.

## Question

Which mismatches are native note or gate bugs, and which come from the measurement?

## Measurement faults fixed first

| Fault | Effect | Fix | Tag |
|---|---|---|---|
| ARM layer taken from `address % 3` | programs with fewer than three sounding layers filed under the wrong layers | layer from bits 31..29 of the word | VERIFIED (run) |
| Native notes without Octave Shift | every shifted layer differed by 12 or 24 | `12 * octave_offset` added to the reported note | VERIFIED (no held-layer pitch difference left but Americana II) |
| Native edges read once per frame | a mono voice taken over between two keys of one frame was not seen | edges read after every key event | VERIFIED (test) |
| Gate word pair counted as two edges | gate period 0, the diff divided by zero | repeated level is one edge | VERIFIED (test) |
| Word counts compared | two words for one note on some mono layers | pitches and steps compared, not words | VERIFIED (run) |

## Result for held layers (arp Off and Gate)

No velocity mismatch. Pitches differ on one layer of 384 programs, and on the same layer in the split run.

| Item | Programs | Finding | Verdict |
|---|---|---|---|
| KB Hold | `C/Crackle n Pd Whl` A | The program stores KB Hold on for layer A (mono, no arpeggio). The ARM sends no note-off; native releases at 700 ms. With `--program-performance` the difference is gone | **Native default is wrong** (VERIFIED on the ARM, not on hardware). Fix blocked, see below |
| Mono, low priority | `E/Americana II` B (Sample) | Releasing the sounding key with higher keys held: the ARM releases the voice; native returns to the next held key | **Native differs** (VERIFIED, listing and run). Low and High priority return only to a key pressed less than 80 ms before the release, on analog layers too ([synth-voice-mode](synth-voice-mode.md) s2.1). Not ported: `ns4-smlo` |
| Gate pattern | `A/Dual Gates` C | Same pattern, one step apart (start phase) | Not a bug shown |

`4 Osc Funk Bass`, control for the row above (last-note priority, releases in reverse order): the ARM does return to the held keys, as native does.

## Arpeggio layers

With KB Sync off the native pattern takes its first step at the first grid point after the engine
starts. The harness restarts the ARM clock at the key press, so the ARM takes it at the key. The
difference is one step (`arp_start`, and `step_period` or `note_length` medians on short windows with
rests or uneven pattern gates). The start phase on hardware is not known, so no change. The late first
key of the step law is in PR #1568.

Step pitches, traced on 2026-12-26 (bean `ns4-arpx`, main after #1668 made the step law default):

| Layer | ARM against native | Cause | Tag |
|---|---|---|---|
| `D/Mirror Image Pad` C, `F/Unclocked Pad` A | different Poly windows | Poly with the stored direction Random: no sequence is reproducible | VERIFIED (program field) |
| `D/Dramatic Opening` A, `F/Ostinato Whl` A, `F/Rudiments` B | only the ARM's first step | The keys arrive one by one and the ARM steps at the first, on a one-key pool (`arm_dsp_event_sweep.py one --keys 60` gives the same first note). Later steps are native's positions | first-key arrival; VERIFIED (run) |
| `E/24 Frames J3` A | first step as above, and native "plays" `[72]` for `[64, 67, 72]` | a Poly voice retriggered on its own note within one frame shows no native edge | measurement (VERIFIED, `voice_edges.rs`) |
| `A/Pinky Lead` A, `F/FM Harpies` C, `A/Horizon Whl` C | none | the default step law (D1668) | VERIFIED (run) |

The diff now reports the key-press step as `arp_key_step`, skips Poly Random and accepts the kept
Poly notes. `arp_notes` is 0 of 384 programs and 0 of the 48 split programs.

No engine cause is left. Why the ARM's one-key step reads the position before the one native's grid
would give it is not traced; it falls in the window PR #1568 covers for Arp without a Pattern.

## KB Hold fixed (2026-12-26)

Applied by default since [D1678](../decisions/D1678-program-kb-hold-by-default.md). Same 384 programs, `native_event_trace` with `--legacy-program-kb-hold` against the default, then `tools/arm_native_event_diff.py`: the one `key_off` layer (`Crackle n Pd Whl` A) is gone and no other row changes.

## Why no engine fix was in this change

KB Hold is applied by `engine/program_perf.rs` behind `FirmwareOptions::program_performance`
(`render_opts.rs`). The fix needs an opt-out flag there, and open PRs change that file. The fix is to apply KB
Hold by default, with the pitch stick part of the switch left opt-in, an opt-out flag and a decision
file: bean `ns4-khld`. Before: 1 layer of 384 programs releases a note the ARM holds. After (measured
with `--program-performance`): 0. Three factory programs store KB Hold on
([program-performance](program-performance.md) s1).

## Limits

- One chord (two for split programs), velocity 100, 0.7 s hold. No pedal, wheel or second key press.
- The ARM harness has no bound sample for most Sample layers.
- Nothing is compared with hardware.

## Implications

- Note pitches, velocity and split zones of held layers match the ARM for these keys, but for one mono layer.
- KB Hold and the Low / High priority return window are the native differences shown.

## Follow-ups

1. `ns4-khld`: apply program KB Hold by default once the open PRs on those files merge.
2. `ns4-smlo`: port the 80 ms window of Low and High priority.
