# Multi-tap reverb: the LLE against the firmware port

- Checked date: 2026-12-23
- Sources: OS 1.66 images of the owner's own update file (git-ignored), factory program "B3 Old Forest", `lle_golden`, `tools/fx_rvb_tap_probe.py`, `tools/fx_rvbmulti.py`, `nord-tools` bin `reverb_lle_ab`
- Question: bean `ns4-69p5`. Does the firmware port `FirmwareFx::reverb` (types 2..11) have the tail and level of the same routine run in the LLE with its real line lengths (D349)?

> **Correction, 2026-12-23** ([reverb-lle-double](reverb-lle-double.md)): the LLE column of section 1 and the non-linearity come from two reverbs in series (the edit also reached the PNO core 1 units). With one reverb the port with the computed words is within 0.5 dB of the LLE on all ten types. The words are still not confirmed against hardware.

## Answer

No. The LLE tail is much longer than the port's, and Booth, Room and Hall are louder by 6.6 to 16 dB. The likely place is the port's tap block: 18 of its 41 words differ from what the ARM computes for the line lengths. **Which word set is right is open.** The port is unchanged.

## 1. LLE against the port

Method: the same program and note rendered in the LLE at `kRvbAmt` 0 (the dry reference), then at the amount under test; the port is fed the dry render; wet = full minus `reverb_dry(amount) x dry` (the port's dry is 4 frames late). Note held 0.58 to 2.9 s, render at 43,402 Hz.

```bash
export NS4_LLE_FIR_ACCEL=1 NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_BOOT_POOLS=1 NS4_LLE_FX_INSTALL=2600,50
NS4_LLE_FX_EDIT="1BA=<type>,1BC=<amount x 65536>" lle_golden --dir <lle dir> --scenario pno-key --ticks 112000 --wav <out> --write --pins <pins>
cargo run --release -p nord-tools --bin reverb_lle_ab -- --dry <a0.wav> --wet <amt.wav> --type <type> --amount <amount> --release-s 2.9
```

Held wet level (dB) and T60 after the release (s, straight-line fit of 0.25 s windows; the render ends about 2 s after the release, so long values are extrapolated). The last column used a local patch of the port that is not merged.

| Type | Amount | LLE | Port | Port with computed words |
|---|---:|---|---|---|
| 2 Booth | 127 | -22.8, 0.8 | -39.0, 0.6 | -21.4, 0.8 |
| 4 Room | 127 | -27.7, 1.4 | -41.3, 0.8 | -23.7, 1.5 |
| 8 Hall | 127 | -34.7, 8.8 | -41.3, 1.6 | -31.4, 7.1 |
| 8 Hall | 38 | -46.8, 4.6 | -57.7, 1.6 | -47.8, 7.1 |
| 10 Cathedral | 127 | -38.0, no decay inside the render | -41.2, 1.7 | -31.4, 14.3 |

Late windows (3.25 to 4.5 s) of Hall and Cathedral at 127: port 6 to 44 dB under the LLE; with the computed words within 4 dB.

The LLE is not linear in the amount (Hall at 38 is 12.1 dB under 127 where the send words say 16.5 dB, and it decays faster). The port is linear. Not explained.

## 2. The two word sets

| Check | Result | Tag |
|---|---|---|
| ARM emulator of the LLE (`nord-arm`, `NS4_LLE_BOOT_POOLS=1`) against unicorn (`fx_rvb_tap_probe.py --ring-a 0xC44 --ring-b 0xA000`), type 8 | all 41 tap words equal | VERIFIED (run) |
| Gain and coefficient words (the other 23) | equal in the committed table, the probe and the LLE | VERIFIED (run) |
| Committed list words | 18 per type and colour carry bits 31 / 30 and are longer than the `0x5000` word line they step through | VERIFIED (run) |
| Computed list words | all shorter than the line | VERIFIED (`test_every_line_word_is_a_step_inside_the_delay_line`) |
| Oracle, signed against unsigned circular bounds (D1110), 10 types x 2 inputs, 3,600 calls | committed words: equal in 0 of 20; computed words: equal in 20 of 20 | VERIFIED (run) |

The computed tap block (41 words per type and colour, the output of the ARM generator) is in `docs/research/data/fx-reverb-tapprobe-lines.csv`; `tools/fx_rvbmulti.py golden --line-words` runs the oracle with it.

Tail of the routine, impulse at amount 127, Schroeder T20 extrapolated (the method of `tests_fw_rvbm_color.rs`), colour 0; the computed row used the same local patch:

| Types | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Committed words (s) | 0.62 | 0.62 | 0.83 | 0.76 | 0.99 | 1.00 | 1.33 | 1.32 | 1.31 | 1.34 |
| Computed words (s) | 0.78 | 0.79 | 1.33 | 1.35 | 3.72 | 3.62 | 8.04 | 7.92 | 19.04 | 18.73 |

**The table `0xC02BB530` is not a T60 table.** An earlier reading took its values (0.58, 0.69, 0.78, 0.98, 1.19, 1.29, 1.42 by size index) for decay times and counted them against the computed words. It is the size multiplier of the tap positions (s3).

## 3. What the table `0xC02BB530` scales

Checked 2026-12-23, OS 1.66.

| Check | Result | Tag |
|---|---|---|
| `0xC020FECC` loads `table[[obj + 0x04]]` into `r4` (`0xC020FEE8`); each of its 70 soft-float multiplies (`bl 0xC0270C80`) takes `r4` times a constant (82, 109, 252, 529, 673, 918, 3425, ... samples at 43,402 Hz), then converts to an integer tap position | the entry is a length factor | VERIFIED (disassembly) |
| The routine calls no `exp`, `log` or `pow` (only float convert, add, multiply, divide and three message sends) | it does not derive a gain from a decay time | VERIFIED (disassembly) |
| `tools/fx_rvb_tap_probe.py --types 4,8 --colors 0 --table-scale 0.5` (and `2`) against `--table-scale 1` (booted ARM in unicorn, lengths `0xC44` / `0xA000`) | all 41 tap words of both types change. At 0.5 the first words halve; at 2 they double for type 4, but type 8 gives the same first words as at 0.5 (probably the fit-to-line clamps; not traced) | VERIFIED (run) |

So the table gives no expected T60, and its mismatch with the computed words is no evidence for the captured ones.

## Update

The computed words are now in the port and are the default ([D1330](../decisions/D1330-reverb-ring-words-on-by-default.md); `--legacy-reverb-ring-words` restores the captured ones) ([fx-rvbmulti-bounds](fx-rvbmulti-bounds.md), "The pointer words"), so the last column needs no local patch.

## Implications

- `ns4-69p5`'s comparison is done; the gap it found stays open. Nothing is ported and no default changes (D22).
- The signed against unsigned bounds question of D1110 depends on which words are right.

## Follow-ups

- Trace the other record fields `0xC020FECC` reads (the table is traced, s3).
- A hardware recording of one Hall or Cathedral note decides between the two tails (needs the keyboard, or a public clip that isolates the reverb).
- The pre-stage `0x124CE8` in front of the reverb ([lle-program-reverb](lle-program-reverb.md) s1) is not in the port; its share of the gap is not measured.
