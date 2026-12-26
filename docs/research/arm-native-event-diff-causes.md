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
| Sample layer, mono, low priority | `E/Americana II` B | Releasing the sounding key with higher keys held: no ARM key word, with releases together or 200 ms apart. Native returns to the next held key | Open. [synth-voice-mode](synth-voice-mode.md) s2 has the ARM returning on analog layers; its sample-voice path is ASSUMED |
| Gate pattern | `A/Dual Gates` C | Same pattern, one step apart (start phase) | Not a bug shown |

`4 Osc Funk Bass`, control for the row above (last-note priority, releases in reverse order): the ARM does return to the held keys, as native does.

## Arpeggio layers

With KB Sync off the native pattern takes its first step at the first grid point after the engine
starts. The harness restarts the ARM clock at the key press, so the ARM takes it at the key. The
difference is one step (`arp_start`, and `step_period` on short windows with rests). Hand check of the
step times: `B/Favorite Video` B, `F/Moving Chords` A, `F/FM Harpies` A, `F/ScissorSplit Whl` B. The
start phase on hardware is not known, so no change. The late first key of the step law is in PR #1568.

Seven layers still differ in pitches at every shift of -1, 0, +1 steps: `E/24 Frames J3` A,
`A/Pinky Lead` A, `D/Dramatic Opening` A, `D/Mirror Image Pad` C, `F/FM Harpies` C,
`F/Ostinato Whl` A, `F/Rudiments` B. Under `--synth-arp-step-law` six differ (`Pinky Lead` and
`FM Harpies` match, `F/Unclocked Pad` appears). In the split run three differ: `A/Horizon Whl` C,
`E/24 Frames J3` A, `F/Ostinato Whl` A. Not traced: bean `ns4-arpx`.

## Why no engine fix is in this change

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

- Note pitches, velocity and split zones of held layers match the ARM for these keys, but for one sample layer.
- KB Hold is the one native default shown wrong.

## Follow-ups

1. `ns4-khld`: apply program KB Hold by default once the open PRs on those files merge.
2. `ns4-arpx`: trace the seven arpeggio layers.
3. `ns4-smlo`: find what the ARM does for a mono Sample layer when the sounding key is released.
