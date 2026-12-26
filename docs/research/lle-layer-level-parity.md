# Boxxx level parity with synth layers A, B, C, the arpeggiator and the piano

- **Checked:** 2026-12-24, OS v1.66, `main` at `63337fe2`; rerun after merging `1cbe86c8` (PR 1520, its FX rate switch off) gave byte identical WAVs at note 43.
- **Sources (local, never committed):** OS v1.66 update file and `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; census image directory ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6); `lle_layer_solo`, `tools/lle_layer_parity.py`, `lle_engine_run`.
- **Question:** with layers B and C, the arpeggiator and the piano in the LLE run, how far is the native level of Boxxx (A:28) from the LLE, layer by layer? (Open item of bean `ns4-87q2`.)

Tags per `.agents/rules/provenance-in-code.md`. No default changed and no engine code touched.

## 1. Short answer

| # | Finding | Tag |
|---|---|---|
| 1 | **Level parity is not reached.** Against the census offsets, native is +1 to +11 dB over the LLE, depending on the part (s2). | EMPIRICAL (one run each) |
| 2 | **Inside the synth setup (one scale, no offset needed), layer C is the outlier:** native C minus A is 3.9 dB (dry) and 4.1 dB (wet) more than LLE C minus A, at both notes. B minus A differs by -0.9 to -1.6 dB dry and -3.5 to -4.5 dB wet. | EMPIRICAL |
| 3 | **The arpeggiators step together.** After one shift of -60 to -70 ms (A, B) or +70 ms (C) the 10 ms envelopes correlate 0.95 (A), 0.87 and 0.79 (B), 0.77 (C), dry. Without the shift they read near 0. The cause of the shift was not traced. | EMPIRICAL |
| 4 | **The synth layers add up.** The three solo runs, summed in power, give the run with all three within 0.13 dB dry and 0.4 dB wet in the LLE (0.12 and 0.0 dB native). The layer results can be read one by one. | EMPIRICAL |
| 5 | **The piano cannot share the synth run.** With `--fx-routing firmware` the SMP transmit ring `DM(0xB2000..0xB2027)` stays 0 for this piano (EP8 Nefertiti), so the piano reaches FX as 0. The same run with `--fx-routing assumed --smp-bus-tap` sounds (host peak 0.145, note 60, 14,000 ticks). The tap reads the layer bus ahead of the SMP post stage (unity gain stand-in, **ASSUMED**, [piano-bus-convention](piano-bus-convention.md)). "Together" below is therefore two LLE runs summed at the host. | VERIFIED (run, s4); the closed post stage gate as the cause is **ASSUMED** |

## 2. Levels

Held note, velocity 100, on at tick 1,500, off at 60,000 (2.4 s), RMS of both channels in dBFS from 30 ms after note on to note off. `gap` = native minus LLE. `residual` = gap minus the median gap of that oracle setup over the factory programs (synth +10.55 dB, piano +8.5 dB, [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s2; **EMPIRICAL**, note 60). The LLE absolute scale is unknown, so a residual of 0 is parity only under that assumption.

| Part | Effects | Note 43 native | LLE | gap | residual | Note 60 native | LLE | gap | residual |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| synth A | dry | -43.4 | -56.7 | 13.4 | +2.8 | -43.4 | -56.7 | 13.4 | +2.8 |
| synth B | dry | -53.3 | -65.8 | 12.5 | +1.9 | -47.6 | -59.3 | 11.8 | +1.2 |
| synth C | dry | -45.0 | -62.2 | 17.3 | +6.7 | -45.0 | -62.2 | 17.3 | +6.7 |
| synth A+B+C | dry | -40.8 | -55.2 | 14.5 | +3.9 | -40.3 | -54.2 | 13.9 | +3.4 |
| piano | dry | -18.3 | -32.6 | 14.3 | +5.8 | -18.4 | -34.8 | 16.4 | +7.9 |
| together | dry | -18.3 | -24.1 | 5.7 | (on native scale) | -18.4 | -26.2 | 7.9 | (on native scale) |
| synth A | wet | -28.6 | -44.5 | 15.9 | +5.3 | -28.6 | -44.5 | 15.9 | +5.3 |
| synth B | wet | -54.7 | -67.0 | 12.3 | +1.8 | -48.8 | -60.2 | 11.4 | +0.8 |
| synth C | wet | -50.2 | -70.2 | 20.0 | +9.4 | -50.2 | -70.2 | 20.0 | +9.4 |
| synth A+B+C | wet | -28.6 | -44.2 | 15.6 | +5.1 | -28.5 | -44.0 | 15.4 | +4.9 |
| piano | wet | -22.5 | -37.0 | 14.5 | +6.0 | -22.4 | -42.3 | 19.9 | +11.4 |
| together | wet | -21.5 | -27.3 | 5.8 | (on native scale) | -21.5 | -30.6 | 9.1 | (on native scale) |

For `together` each LLE run is first raised by its setup offset, so its gap is already a residual.

- A and C do not follow the key: their WAVs are byte identical at notes 43 and 60, native and LLE.
- The piano dominates the sum: dry `together` native equals the piano alone within 0.1 dB.
- The dry piano envelope matches (correlation 0.99). The wet one does not (0.51 at note 43, 0.42 at note 60): the piano effect chain differs; not attributed.
- Master compressor is off in this program, so summing the two LLE runs misses no shared dynamics.

## 3. Configuration

| Run | LLE options | Chips |
|---|---|---|
| synth A, B, C, all | `--fx-routing firmware --master-clock --keep-boot-ports --volume 127 --fx-reverb <type>` | PNO, ORG, FX |
| piano | `--fx-routing assumed --smp-bus-tap --library <npno> --npno <npno>` and the same boot and reverb options | SMP, FX |

This is `tools/lle_full_census.py`'s own configuration, reused unchanged. It replaces the older `--synth-tap` and `--boot-log` route of [lle-synth-layer-gain-path](lle-synth-layer-gain-path.md): the synth voices arrive by the firmware wiring and the program words by the boot recall. One reverb type stands for each run (**ASSUMED**, census rule). The native side is the default `FirmwareOptions` at 43,402 Hz.

## 4. Reproduce

`D` is the census image directory, `BK` the factory backup, `W` a scratch directory (vendor-derived, keep it out of git).

```bash
cargo build --release -p nord-tools --bin lle_layer_solo --bin lle_engine_run
target/release/lle_layer_solo BK "Program/Bank A/Boxxx.ns4p" W --ticks 72000 \
    --event 1500:on:43:100 --event 60000:off:43
uv run python tools/lle_layer_parity.py run --work W --lle-dir D --note 43 --jobs 4
uv run python tools/lle_layer_parity.py report --work W
# note 60: the same three commands with 43 replaced by 60
# finding 5: the piano part on the firmware routing, watching the SMP transmit ring.
# Dp is a copy of D (the arm/ directory copied, not linked) holding the piano-only program.
cp -r D Dp
uv run python tools/make_program_eeprom.py D/arm/eeprom.bin W/progs/Bank_A__Boxxx__piano.ns4p Dp/arm/eeprom.bin
P=W/sounds/Electric__EP8_Nefertiti_XL_6_2.npno
target/release/lle_engine_run --dir Dp --runs 1 --ticks 8000 --keep-boot-ports --volume 127 \
    --fx-routing firmware --note-on 1500:60:100 --library $P --library-layer A \
    --library-bind-after 200 --npno $P --probe smp:0xB2000:40
# -> probe smp:0xb2000+40: peak 0.000000; "firmware routing, peak |word| delivered": smp 0.000000
```

The ten runs of one note take about 6 minutes on 4 cores.

Update 2026-12-25: with `--smp-gates` the piano shares the synth run ([lle-mixed-program-piano](lle-mixed-program-piano.md)).

## Implications

- No level change follows: the absolute scale is unknown and the piano tap is a stand-in. No default is changed.
- Layer C (analog oscillator, band pass, synth amp effect) is the next synth target: its 4 dB against A is there with effects off and does not depend on any offset.
- The D341 note's "level parity needs layers B, C, arp and piano in the run" is answered for layers B, C and the arp. The piano in the same run waits for a piano oracle with a real post stage (bean `ns4-fsp1`).

## Follow-ups

- Why the SMP post stage stays silent on the firmware routing for EP8 while [lle-fx-routing](lle-fx-routing.md) s3 measured a small signal for EGrand.
- Ablate filter and resonance on layer C alone (`lle_census_native --ablate`, same ablation on both sides).
- The fixed step shift between the native and LLE arpeggiator clocks.
- The hardware clip was not compared again: it is the whole mix at an unknown video level.
