# Audit of the stored switches of organ, synth, FX and routing

- **Checked:** 2026-12-29, Linux x86_64, `main` at `55538a84`, OS v1.66 (`NS4_WAVE_TABLES` set), release build.
- **Sources (local, never committed):** factory bank v1.66.
- **Question:** which stored switches and options change nothing, or almost nothing, in the sound? Follows issue 1977 (string resonance, pull request 1998); piano sound options are not covered here.

## 1. Method

`switch_audit` (`crates/nord-tools/src/switch_audit.rs`) sets one field of the decoded program to its neutral value, renders both programs with the same 2.5 s of MIDI and reads the RMS of the difference against the signal. Morph amounts and the synth vibrato mode get wheel, pedal and aftertouch at full. A field counts only on a layer of the start scene with a level above 0. Each option stops after 12 programs, so these are samples, not the whole bank. All numbers are **EMPIRICAL**; -40 and -60 dB are tool thresholds (**ASSUMED**). -200 dB means bit identical.

```bash
switch_audit "$BK" > a.jsonl
switch_audit --summary a.jsonl
switch_audit "$BK" --options <names> [--engine-flags "--synth-layer-pan --program-fx-global"]
```

Data: [switch-audit-2026-12-29.csv](data/switch-audit-2026-12-29.csv), column `run`. All three runs come from the committed tool. The tables below use `default` unless the opt-in column says otherwise. `--summary` reads the JSONL of a run, not this CSV.

| `run` | Engine flags | Options |
|---|---|---|
| `default` | none | all |
| `pan-and-global-optin` | `--synth-layer-pan --program-fx-global` | 11 options (`--options`): `global.global_fx.compressor`, `global.global_fx.delay`, `global.global_fx.reverb`, `global.master_clock_kbd_sync`, `organ.vibrato_on_b`, `piano.fx.comp_fast`, `synth.fx.comp_fast`, `synth.glide`, `synth.pan`, `synth.vibrato_mode`, `synth.voice_priority`. Arp Range, Zig Zag, Sample dynamic, LFO clock and LFO shape (section 3) were run in `default` only |
| `firmware-all` | `--firmware-all --firmware-routing` | the same list |

Limits: program fields only. **GUI controls and plugin parameters were not rendered one by one.** Fields of organ layer B also count when only layer A plays.

## 2. Silent, and the player would expect a change

| Stored option | Programs silent | With the opt-in | Cause |
|---|---|---|---|
| Synth layer Pan | 12 of 12 (bit identical) | 0 silent with `--synth-layer-pan`; not part of `--firmware-all` | opt-in engine |
| Reverb GLOBAL | 12 of 12 | 3 of 12 silent with `--program-fx-global` | opt-in (D1983) |
| Compressor GLOBAL, Delay GLOBAL | 7 of 7, 5 of 5 | still bit identical with `--program-fx-global` | not traced (same result in [program-globals](program-globals.md) s6) |

## 3. Silent, not decided

| Option | Programs silent | Note |
|---|---|---|
| Master Clock keyboard sync | 8 of 8 | the engine restarts only the position word the effects read. Values 1 and 2 and a second chord gave no difference, also on programs with synced effects or LFOs |
| Compressor Fast | 5 of 8 piano, 1 of 3 synth | audible up to -18 dB on others; probably no gain reduction at this level, not shown |
| Arp Range, Zig Zag | 3 of 12, 3 of 6 | the script may be too short for the arpeggio to reach the difference |
| Sample dynamic | 3 of 9 | those samples may hold no velocity data |
| Glide | 1 of the 4 silent (`Unclocked Pad` layer C) | Legato is on and the difference is still zero |
| LFO clock | `Calling Whl` | amount 0.46 on Osc Ctrl, no difference |
| LFO shape | `Circus Box` | amount 0.06 on the filter cutoff, -63 dB (under the -60 dB threshold, not bit identical) |
| Synth vibrato mode | `Space Drama II` | vibrato amount above 0, controllers at full, no difference |

## 4. Silent because another control is off (expected, **ASSUMED** to match the hardware)

| Option | Gate |
|---|---|
| EQ bands | Amp section off |
| Delay feedback effect type | feedback 0 |
| LFO shape, LFO clock, Osc envelope to pitch | amount 0, or LFO destination Off (exceptions in section 3) |
| Glide | neither Mono nor Legato (3 of the 4 silent) |
| Voice priority | Mono off (`Broken Chip`, `Soul Bass Split`) |
| Synth vibrato mode | vibrato amount 0 (`J3 Open Sky`) |
| Organ percussion | model is not B3 (`Tiny Transistor`), or layer A off (`Vibra-Spin Whl`) |
| Pattern | arpeggiator off |
| Organ B vibrato, percussion, octave, bass | layer B off |
| Split | all notes in one zone |

Every other option of the `default` run is above -40 dB on at least half of its programs, except `organ.fx.delay_mode` (one program, `Vintage Vox J3`, -41 dB).

## 5. All keys or types treated alike where the file or firmware differs

Read from the code comments and the debt table; none was measured here.

| Place | Engine | File or firmware |
|---|---|---|
| Organ key click (`organ/keyclick.rs`) | one assumed noise burst for every organ model and key | B3 key-down is a burst of weight words, no noise (D1619) |
| Vox, Farfisa, B3 Bass tone (TD-04) | legacy sine wheels by default | own generators, opt-in |
| Farfisa and Pipe vibrato | the scanner model by default | own LFO or detuned copies (`--farfisa-vibrato`, `--pipe-vibrato`) |
| Piano soft pedal (`piano/soft_pedal.rs`) | residual measured at note 60, used on all keys | differs by key |
| Piano timbre, Clavinet class (`piano/timbre_gain.rs`) | rocker modes have no gain table | the firmware stores modes per class; older Electric files have three modes, not ported |
| Piano level (`piano/npno_level.rs`) | the per-key bytes and the two-voice rule are an opt-in model | per-key signed bytes and a class byte |

## Implications

The clearest defects a player meets are the synth layer Pan and the GLOBAL buttons. Each already has its code path or a note; turning them on is the owner's decision.

## Follow-ups

Beans `ns4-swp1` (Pan), `ns4-swg1` (GLOBAL), `ns4-swr1` (GUI and plugin parameters, organ B gate).
