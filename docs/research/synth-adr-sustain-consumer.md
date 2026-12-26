# The 0.5 decay floor of `--synth-fw-adr-law` on the amp

- **Checked:** 2026-12-22
- **Sources (local, never committed):** factory bank v1.66; `optin_sweep`; LLE (`lle_engine_run`, boot logs from `tools/arm_bulk_tables.py capture` of three edited PURE saw programs); `sharc-sys` taps of the ORG core 2 envelope frame. Background: [synth-env-law](synth-env-law.md), [synth-env-rates-settled](synth-env-rates-settled.md), [synth-env-pass-period](synth-env-pass-period.md).
- **Superseded in part (2026-12-23):** the filter floor kept here is removed, D1380, [synth-filter-env-floor](synth-filter-env-floor.md). Text below is as measured then.
- **Since 2026-12-23** the full emulation does observe the amp: it has no 0.5 stop ([synth-amp-env-no-stop](synth-amp-env-no-stop.md)).
- **Question:** why does `--synth-fw-adr-law` move factory programs by up to 14 dB and add clipping programs, and which stage of its consumer is wrong?

## 1. Cause

`with_oracle_law` gave the amp and the filter the same decay record, `thr = 0.5`. The strip path uses the amp chain level as the audible gain, so every amp with a finite Decay held at -6 dB instead of fading.

The floor is VERIFIED on the chain output. It was never VERIFIED as an audible gain (D210 says ASSUMED). Three things speak against it for the amp:

| Evidence | What it says | Tag |
|---|---|---|
| Manual p.33 | Decay at max is sustain; below max the sound fades while the key is held | EMPIRICAL (document) |
| Firmware display times (`synth-env-pass-period` s2) | the Decay time is the time to fall 40 dB; a floor at -6 dB cannot reach it | VERIFIED table, reading ASSUMED |
| Factory sweep (below) | the amp floor causes three of the four jumps over 6 dB | measurement |

## 2. What the oracles can and cannot show

| Oracle | Result |
|---|---|
| ORG core 2 (`sharc-sys`) | the amp chain `DM(F-20)` follows the records. The output stage that would read it is not installed ([synth-e2e-oracle-vs-native](synth-e2e-oracle-vs-native.md) s3) |
| LLE, `--synth-tap` | the ARM sends the program's envelope words (attack `0xF9000000`, decay `0xEA000000` / `0xFD000000` at `0xE001A..B`). The tapped audio is flat within 0.3 dB from 20 ms to 2 s for decay 288 ms and 1.2 s, and from the first block for a 600 ms attack. The tap is before the amp envelope |
| LLE, main output | silent: the synth is not routed to it |

So no local oracle observes the amp gain. Neither keeping nor removing the floor can be verified against one.

The filter is different: its chain level times the amount reaches the cutoff coefficient tap (`DM(0xC2925)`), so its floor stays. It is still the image default of the record; a runtime writer of that word has not been found, and none appears in the LLE boot log.

## 3. Factory sweep

384 programs, notes 48 / 55 / 64 / 72 at velocity 100, 2 s, key release at 1.5 s, switch against default.

| Variant | Over 1 dB | Over 6 dB | Median | p90 | Max | New clips |
|---|---:|---:|---:|---:|---:|---|
| Floor on both chains (D210) | 37 | 4 | 0.60 dB | 1.12 dB | 14.21 dB | `Wooden Queen` (9 samples), `Ice Pad` (1) |
| Floor on the filter only (this change) | 25 | 1 | 0.04 dB | 0.93 dB | 9.61 dB | `Wooden Queen` (9), `Ice Pad` (14) |
| No floor at all (diagnostic, not applied) | 16 | 0 | 0.51 dB | 0.83 dB | 2.80 dB | `Ice Pad` (1) |

Level change per program, to separate the two floors:

| Program | Both floors | Filter floor only | No floor | Cause |
|---|---:|---:|---:|---|
| `Circus Box` | +14.21 | +2.20 | +1.99 | amp |
| `Danceflr Peak MW` | +7.24 | +1.04 | +1.04 | amp |
| `Chip Bass` | +6.23 | +1.22 | +1.19 | amp |
| `90s Organ` | +5.68 | +0.96 | +0.74 | amp |
| `Daft Lead` | +8.72 | +9.61 | -0.15 | filter |
| `J3 Warm 80s Brs` | +3.44 | +4.19 | +0.79 | filter |
| `Pillow Fight` | -5.11 | -4.35 | -0.35 | filter |
| `ScissorSplit Whl` | -5.60 | -5.45 | -2.80 | filter and attack |

- The amp floor is fixed here. `Ice Pad` clips 14 samples because its Hold amps no longer droop under the oracle record; `--synth-settled-rates` clips it by 15.
- The filter floor is the open cause: `Wooden Queen`, `Daft Lead`. It is kept because the oracle shows it reaching the cutoff tap.
- The "no floor" build also lets a Hold amp droop (threshold 0), which is its median of 0.51 dB.

## 4. Settled rates (D237), no change

`--synth-settled-rates` in the same sweep: 265 programs change, 7 over 1 dB, median 0.02 dB, max 2.66 dB, one new clip (`Ice Pad`, 15 samples, 0.92 peak by default).

The consumer was checked: one pass is 2 DSP frames, converted to host frames by the sample rate (`strip_path.rs`, `period_frames`). No wrong scale was found there. The clip failures of D237 stand: the slower, correct filter attack exposes the default envelope to cutoff path (96 semitones, EMPIRICAL) and the cutoff factors fitted under it ([synth-env-level-link](synth-env-level-link.md)). `synth_12db` loses 1.80 with the default path and 0.13 with `--synth-fw-env-law`. The law itself still fails on the SUPER LP12 pad. That needs the hardware clips and an audio path through the oracle.

## 5. Implications

- `--synth-fw-adr-law` now takes from the oracle law the amp attack and the filter envelope only. The amp decay, release and Hold behave as with `--synth-settled-rates`. The 4 % Hold droop of the oracle chain is no longer applied to the amp.
- The D237 clip table column "+ `--synth-fw-adr-law`" was measured with the floor on the amp and needs a rerun.

## Follow-ups

- Rerun the 17-clip guard with `--synth-fw-adr-law` and with `--synth-settled-rates`.
- Look for a run time writer of `DM(0xC0DCE)`: it would settle the filter floor (`Daft Lead`, `Wooden Queen`).
- Done 2026-12-24: the voice is multiplied by the chain value times velocity in the Filter Drive stage ([synth-voice-output-stage](synth-voice-output-stage.md)). No offset is removed there, and the full run shows no 0.5 stop ([synth-amp-env-no-stop](synth-amp-env-no-stop.md)).

## 6. A hardware recording of a short arpeggio step (2026-12-23)

A forum user's recording of their own program (not in git, not heard here; the envelope figures are as relayed, `EMPIRICAL`): arpeggio at 128 BPM in 1/16 (117 ms a step), amp attack 11, decay 21, release 26, delay **on**. Hardware holds about 50 ms, then is 23 dB down by the next step. The engine was reported at 19 dB down at 35 ms with a click.

One strike of those amp knobs, no effects, velocity 100, level in dB (native: `synth/tests_envelope.rs::a_short_decay_fades_within_one_arpeggio_step`):

| Time | default (stale tables) | `--synth-settled-rates` | `--synth-fw-adr-law` | ORG core 2 amp chain law with its 0.5 floor |
|---|---:|---:|---:|---:|
| 20 ms | -28 | -16 | -1 | -6 |
| 35 ms | -54 | -31 | -16 | -6 |
| 50 ms | -79 | -46 | -31 | -6 |
| 100 ms | below -60 | below -60 | below -60 | -19 |
| 116 ms | below -60 | below -60 | below -60 | -29 |

The last column is computed from the section 2 chain law of [synth-adr-and-strip-law](synth-adr-and-strip-law.md) and the settled tables, with the key off at 2/3 of the step (78 ms): it is the LLE chain level, which section 2 says is not known to be the audible gain.

- The reported -19 dB at 35 ms is **not** reproduced by the amp envelope. The program's delay, or a render setting that is not recorded here, would have to supply the rest.
- The default strike is down 28 dB after 20 ms: a short blip. That it is what is heard as a click is an inference.
- The hardware's hold fits the floor column in shape (flat, then a fall) better than any native law, but not in time: the floor holds to the key off at 78 ms, the recording to about 50 ms. With delay on, neither figure is a clean envelope. Nothing is tuned to it.
- To settle the floor: a recording of the same patch **with delay off**, one long held key (does the level stop falling?) and one arpeggio step.
