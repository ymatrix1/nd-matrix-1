# The LLE ran the program reverb twice; one reverb matches the port

- Checked date: 2026-12-23
- Sources: `lle_golden` with the owner's own OS 1.66 images (git-ignored), factory program "B3 Old Forest", `crates/nord-lle/src/fx_unit_edit.rs`, `fx_effect.rs`, `nord-tools` bin `reverb_lle_ab`
- Question: PR 1258 left open why the LLE's wet level at `kRvbAmt` 38 is 12.1 dB under 127 (send words: 16.5 dB) and decays faster (4.6 s against 8.8 s).

## Answer

The measurement was of two reverbs in series, not of a level law. `NS4_LLE_FX_EDIT` delivered `kRvbType` and `kRvbAmt` to all 12 FX units. L3 and L9 are on PNO core 1, the chip that renders the piano, so the note was reverberated there and again on FX core 1. At 127 the dry word is 0, so the output was the reverb of the reverb; at 38 it was mostly one reverb.

With the edit limited to the FX core 1 units (`NS4_LLE_FX_EDIT_UNITS=fx1`, new; the live engine of `fx_effect.rs` already does this):

| Item | All 12 units (PR 1257 / 1258) | FX core 1 units |
|---|---|---|
| PNO core 1 output at amounts 0, 38, 127 | differs; at 38 it is `0.98867 x (amount 0) + 0.150105 x (amount 127)`, residual -143 dB | identical (dry) |
| Wet at 38 against 127 after the release, Hall | -12.1 dB held, T60 4.6 against 8.8 s | -16.4 to -16.5 dB, T60 7.0 s at both |
| Fitted wet coefficient at 38 | falls from 0.30 to 0.07 | 0.14990 (word 0.150105) |

The LLE stage is linear and follows the send words. There is nothing to change in `fw_map`.

## A second dry path in the harness

The FX core 1 output is `D + dry x B + send x wet(B)`. `B`, solved from the three renders, is 0.1516 times the PNO core 1 output 4 frames late (residual -104 dB), which checks the dry and send words independently. `D` does not pass the reverb (about 0.19 times the piano output, filtered). It is probably the harness's direct `pno1` to `fx1` route next to the strip transmit (ASSUMED, not tested). So the dry to wet balance of an LLE render is not the hardware's, and every comparison below takes `D` out: `bus = a0 - D`, `wet = a127 - D`.

## One LLE reverb against the port

The piano buses run the 2-frame routine `0x1211C1` ([lle-program-reverb](lle-program-reverb.md) s1); the port is the 4-frame routine `0x120FDB` of the synth buses. Both call the core `0x120D8A`. Held wet level (dB, the second before the release), T60 after it (s, straight-line fit over the remaining 1.6 s or so, so long values are rough) and the sample-by-sample difference under the LLE wet (dB, no gain fitted). Data: [fx-reverb-lle-single.csv](data/fx-reverb-lle-single.csv).

Since [D1330](../decisions/D1330-reverb-ring-words-on-by-default.md) the ring words are the default.

| Type, amount 127 | LLE | Port, captured words (`--legacy-reverb-ring-words`) | Port, ring words (the default since D1330) | Difference, ring words |
|---|---|---|---|---:|
| 2 Booth | -28.2, 1.5 | -45.8, 1.1 | -28.2, 1.1 | -19.9 |
| 3 Booth var | -28.2, 1.4 | -45.6, 1.1 | -28.2, 1.1 | -19.5 |
| 4 Room | -30.6, 1.5 | -48.1, 1.1 | -30.6, 1.5 | -18.1 |
| 5 Room var | -30.3, 1.6 | -47.9, 1.2 | -30.3, 1.5 | -20.8 |
| 6 Stage | -39.4, 4.6 | -48.4, 1.2 | -38.9, 4.6 | -13.8 |
| 7 Stage chorale | -35.7, 4.5 | -44.7, 1.2 | -36.1, 4.2 | 0.4 |
| 8 Hall | -38.1, 7.0 | -48.1, 1.6 | -38.2, 6.9 | -18.9 |
| 9 Hall chorale | -39.6, 8.1 | -45.7, 1.5 | -40.0, 7.2 | -0.7 |
| 10 Cathedral | -38.2, 15.1 | -48.0, 1.7 | -38.2, 14.0 | -17.0 |
| 11 Cathedral chorale | -39.9, 17.9 | -45.6, 1.6 | -39.6, 14.7 | 0.6 |

Hall at 38: LLE -54.6 dB, port with ring words -54.7 dB, captured words -64.6 dB.

- With the ring words the held level is within 0.5 dB for all ten types. With the captured words (the default before D1330) it is 6 to 18 dB low.
- The chorale types match in level but not sample by sample. Their first 0.3 s match better (-6 to -12 dB) than later ones; a modulation that starts at another phase would do this (ASSUMED, not tested).
- The rest of the difference on the other types is not traced. `0x1211C1` has no fs/4 filter banks and `0x120FDB` has; that is a candidate (ASSUMED).

## What this does and does not show

- It shows that the port with the ring words reproduces the firmware in the simulator: routine, words and level law.
- It does **not** show that the hardware uses these words. The simulator and the port get the line lengths from the same ARM code run in emulation, so a missing input there would be wrong in both. The ARM table once read as T60 is a size multiplier ([reverb-lle-vs-port](reverb-lle-vs-port.md) s3). A hardware recording decides it.
- Whether the instrument also sends the reverb edit to the two PNO core 1 units is not known.
- The demo video comparison of the two word sets ([fx-rvbmulti-bounds](fx-rvbmulti-bounds.md), "The two word sets against the demo video") neither contradicts nor proves the ring words.
- No default changes here. The D22 clip guard was not run: the reference clips are not in this environment. The words are on by default since D1330 (owner approval, `--legacy-reverb-ring-words` restores the captured ones).

## Reproduce

```bash
export NS4_LLE_FIR_ACCEL=1 NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_BOOT_POOLS=1 NS4_LLE_FX_INSTALL=2600,50 NS4_LLE_FX_EDIT_UNITS=fx1
NS4_LLE_FX_EDIT="1BA=<type>,1BC=<amount x 65536>" lle_golden --dir <lle dir> --scenario pno-key --ticks 112000 --wav <out> --write --pins <pins>
```

Run amounts 0, 38 and 127, then `D = (a38 - 0.98867 a0 - 0.150105 a127) / (1 - 0.98867 - 0.150105)` and:

```bash
cargo run --release -p nord-tools --bin reverb_lle_ab -- --dry <bus.wav> --wet <wet.wav> --type <type> --amount 127 --release-s 2.9 --ring-words
```

## Implications

- The wet level item of `ns4-ubmo` against the LLE is closed: the send words are the law.
- The ring words have an end-to-end LLE match on all ten types. With the clip guard (3.481 to 3.472) that made them the default (D1330).

## Follow-ups

- Port the 2-frame routine `0x1211C1` for the piano buses and see whether the remaining difference goes.
- A hardware recording of one Hall or Cathedral note.
