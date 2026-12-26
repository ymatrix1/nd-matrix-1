# A three-zone forum program: hardware recording against core and LLE

- **Checked:** 2026-12-24
- **Sources (local, never committed):** an `.ns4p` and a 30 s mp3 of a real Stage 4 playing it, both from a Nord User Forum post ([forum-posts](forum-posts.md)) and supplied by the owner; `ns4 render-patch` built at `6d5b83922`, with the factory backup; `lle_engine_run` (firmware routing, effects off, velocity 90). Derived numbers only; no audio, program or played notes are tracked. The renders were driven by hand-read note times in throwaway scripts, so the tables are not reproduced by a tracked tool.
- **Question:** does core handle the features this program uses, and on the passages where the notes can be identified, how do the default core and the LLE differ from the recording?

## 1. The recording and what can be compared

The mp3 is 320 kbps with two identical channels, so stereo width cannot be judged. It was played live into a DAW; level, EQ and any processing on the way are unknown. Levels are therefore compared only within the recording.

| Passage | Content | Note identification (EMPIRICAL) | Used |
|---|---|---|---|
| A, about 1 to 8 s | the bass layer alone, one voice at a time | high: a harmonic-sum fundamental estimate and a fit against per-key core renders agree, and the repeated phrase repeats | yes |
| B, 9.16 to 9.53 s | one brass chord over the bass | high: each pitch of the chord is within 10 cents of a core render of the matching key | yes |
| other brass chords, about 9.5 to 17 s | further chords with other layers | low (template fit residual about 0.6) | no |
| struck notes, about 18 to 28 s | long decaying notes over the bass | not identified: tails overlap | no |

The bass layer's level and filter do not follow velocity in this program, so passage A does not depend on how hard the keys were played. The chord's level does.

### Method

Every measured figure in this document is EMPIRICAL: one recording, compared with renders, times read by hand, render times shifted to the recording's.

| Figure | Analysis |
|---|---|
| Band energy | Hann window over the whole segment, 65,536-point FFT of the mean of L and R at 48 kHz, power summed per band. Passage A averages the dB values of its two segments |
| Harmonics (`h2..16`) | Hann window over the segment, 131,072-point FFT, largest magnitude within 2 % of each multiple of the fundamental, against harmonic 1; dB averaged over the two segments |
| Chord against bass level | RMS of the unwindowed mono segment, 9.16 to 9.53 s minus 1.09 to 1.34 s |
| Attack | 1 to 8 kHz band, RMS in 10 ms steps |
| Vibrato | the 4th harmonic isolated by a smooth FFT mask of about 9 % each side, instantaneous frequency of the analytic signal, amplitude-weighted over 20 ms; rate and amplitude of its strongest 2 to 12 Hz component. Windows 3.08 to 3.45 s and 7.17 to 7.72 s |
| Pitch (section 6 and the chord check) | spectral peaks, Hann window, 131,072-point FFT |
| Note fit | mean magnitude of 8,192-sample Hann frames, non-negative least squares against one core render per key |

## 2. Does core handle the program's features?

Each decoded value was changed by one bit flip (CRC rewritten) and the same synthetic phrase rendered before and after, in scene I and, with `--cc 8:127@0`, scene II.

| Feature | Default core |
|---|---|
| Three-way split and per-layer key zones | changes the output |
| Two scenes | rendered; scene II is selected with the CC above |
| Synth layers (three) and piano layers (two) | change the output |
| Piano timbre, touch, dynamic compression, unison | change the output |
| EQ, drive, mod 2, reverb, delay per layer | change the output |
| Wheel morph | changes the output (scene I) |
| Aftertouch vibrato on the bass | the engine handles channel aftertouch (`engine/vibrato_ctrl.rs` tests), but `render-patch` cannot send it |
| Synth unison (set on two layers) | **ignored** unless `--synth-stage-unison` |
| Synth filter drive (set on two layers) | **ignored** unless `--synth-filter-drive` |
| Pedal noise, string resonance | not exercised (no pedal events) |

The program file's scene II enables only the two piano layers, over the whole keyboard. The description given with the file has bass and pad there too, so the file may not be the exact state that was played.

## 3. Passage A: the bass alone

Band energy in dB against the 30 to 120 Hz band, mean of two sustained segments (1.09 to 1.34 s and 5.08 to 5.33 s). `h2..16` is the mean absolute difference of harmonics 2 to 16, each against the fundamental.

| Source | 120 to 500 Hz | 500 to 2000 Hz | 2 to 5 kHz | h2..16 against the recording |
|---|---:|---:|---:|---:|
| Recording | -4.2 | -17.0 | -65.6 | |
| Core, default | -6.0 | -13.0 | -44.4 | 3.4 dB |
| Core, `--synth-fw-cutoff` | -4.0 | -14.6 | -66.8 | 3.0 dB |
| Core, `--synth-fw-filter` | -3.8 | -17.0 | -71.6 | 2.7 dB |

- The default core is **21 dB brighter than the hardware from 2 to 5 kHz** and 4 dB brighter from 500 to 2000 Hz. The same recording carries strong content above 2 kHz when the brass plays, so it is not simply low-passed.
- The existing opt-in `--synth-fw-cutoff` (default off, [D22](../decisions/D022-opt-in-firmware-paths-in-nord-core-defaults-change-only-when.md)) comes within 1.2 dB from 2 to 5 kHz. `--synth-fw-filter` matches 500 to 2000 Hz and is 6 dB darker above.
- Late in a long note (7.35 to 7.70 s, with vibrato) the gap remains: 2 to 5 kHz is -60 in the recording, -35 default and -53 with `--synth-fw-cutoff`. The opt-in does not close all of it there.
- `--firmware-all` and `--synth-filter-drive` (also with `--synth-stage-unison`) leave the band figures within 1 dB of the default.
- Above 5 kHz the recording is 70 dB down, which may be its own noise floor; it is not compared.

## 4. Passage B: brass chord over the bass

Band energy in dB against 150 to 500 Hz, mono mean of each render.

| Source | 0.5 to 1k | 1 to 2k | 2 to 4k | 4 to 8k | 8 to 16k |
|---|---:|---:|---:|---:|---:|
| Recording | -3.4 | -4.8 | -5.7 | -8.7 | -17.9 |
| Core, default | -3.7 | -5.7 | -3.4 | -5.7 | -12.0 |
| Core, `--synth-fw-cutoff` | -4.7 | -6.9 | -4.8 | -8.7 | -19.8 |
| Core, `--synth-stage-unison --synth-filter-drive` | -4.4 | -7.0 | -6.3 | -7.8 | -14.4 |
| Core, `--synth-fw-cutoff --synth-stage-unison` | -5.3 | -8.1 | -7.5 | -10.6 | -22.2 |

- The default is 2 to 6 dB brighter from 2 to 16 kHz. `--synth-fw-cutoff` alone is within 2.1 dB in every band.
- Unison detune spreads energy into the side channel, which the mono mean drops. How the recording was folded to mono is unknown, so the unison rows are weak evidence either way.
- The chord sits 2.4 dB above the bass note in the recording and 6.5 dB above it in the default core (6.3 with `--synth-fw-cutoff`). The chord's playing velocity is unknown, so this is not attributed.
- The attacks do not differ at 10 ms resolution.

## 5. Aftertouch vibrato

The two long bass notes in the recording vibrate at 4.9 and 5.3 Hz; the program stores 5.26 Hz. With the program's vibrato mode flipped to On, core runs at 5.3 to 5.5 Hz with an amplitude of 38 to 39 cents (39 to 42 with `--synth-vibrato-law`), against 44 to 64 cents in the recording. The windows hold only two or three cycles and the pressure is unknown, so no depth difference is claimed.

## 6. LLE

On 2026-12-24 the LLE could not be used as a reference: a single held bass key and a single held brass key both came out about 1.7 to 1.8 semitones sharp of the core render and of equal temperament, and the pitch varied from note to note in the multi-note runs. A centred pitch bend and turning off the bass's oscillator pitch envelope left the single-key pitch unchanged.

**Rechecked 2026-12-26: the size of the offset is that of a wrong read rate.** `lle_engine_run` writes its WAV at the DSP frame rate (43,402 Hz in the header), core renders at 48,000 Hz, and this note's method assumes 48 kHz (section 1). `12 log2(48000 / 43402.34) = 1.74` semitones. Factory programs, effects off, OS v1.66, LLE against the native render at 43,402 Hz (EMPIRICAL, one run each, `tools/wav_pitch_offset.py`):

| Renders | LLE at its header rate | LLE read as 48 kHz |
|---|---|---|
| Two split programs and `Smooth Lead`, keys 36 and 67, velocity 90 (6 renders) | 0.00 to +0.05 st | +1.60 to +1.75 st |
| 8 synth programs, note 60, velocity 100 | -0.05 to +0.10 st | not run |

The 6 renders are `M Lead Pad Split`, `Funk Hit Split` and `Smooth Lead`. This is an inference about the 2026-12-24 script, which was not kept: the forum program is a local file of the owner and was not rerun. The note-to-note variation of the multi-note runs is not explained by a constant rate error. `lle_engine_run` still has no aftertouch input.

**Likely cause (2026-12-25, ASSUMED until this program is rendered again): the analysis rate, not the LLE.** `lle_engine_run` writes its WAV at the DSP frame rate, 43,402 Hz, and the figures of this note were taken at 48 kHz (section 1). Reading such a file as 48 kHz raises every pitch by `12 log2(48000 / 43402.34) = 1.74` semitones, the offset above; a centred bend or a pitch envelope would not move it. The same figure appears in [smp-voice-pitch](smp-voice-pitch.md) for an SMP tap read at 48 kHz. Read at the header rate, factory synth programs sound on key in the LLE (`Super Org Punch` note 60: 262 and 523 Hz). This does not explain pitch varying between notes in the multi-note runs. To settle it, take the rate from the WAV header and measure the two single keys again.

The piano scene was not run on the LLE: the two piano sounds are not extracted on this machine, and no piano passage was solid enough to compare.

## Implications

| Difference | Class | State |
|---|---|---|
| Bass far too bright above 2 kHz | gap between the default core and core's own firmware cutoff port | closed in sustained early segments by `--synth-fw-cutoff`; about 7 dB remains late in a long note |
| Brass chord brighter above 2 kHz | same | within 2.1 dB with the opt-in |
| Synth unison and filter drive not applied | known opt-ins, default off | this recording does not decide them |
| Chord against bass level | undecided | velocity unknown |
| Vibrato depth | undecided | rate agrees |
| LLE synth pitch | most likely read at 48 kHz instead of 43,402 Hz (section 6) | program not rerun |

This is one program and one recording. It is evidence for the `--synth-fw-cutoff` default decision, not enough to flip it: the census against the LLE has that switch better on 95 programs and worse on 45 ([native-vs-lle-sweep](native-vs-lle-sweep-2026-12-23.md) s5). No constant and no default changes here.

## Follow-ups

- Rerun the LLE for passage A and B, reading the WAV header rate (`tools/wav_pitch_offset.py` checks the pitch first).
- Make `render-patch` able to send channel aftertouch, so the vibrato can be rendered as played.
- Compare the piano scene from a recording with isolated piano notes.
