# Multi-tap reverb: which circular-buffer rule its fingerprints use

- **Checked:** 2026-12-22.
- **Sources:** `tools/fx_rvbmulti.py golden`, `sharc-fx`, `git bisect`, the FX core 2 SRAM image of v1.66 (local); [D1110](../decisions/D1110-sharc-plus-circular-buffer-bounds-are-signed-compares.md), [sharc-fx-sim-diff](sharc-fx-sim-diff.md).
- **Question:** why did `sharc-fx` return a silent multi-tap reverb (types 2..11), and which rule do the committed fingerprints follow?

## Cause

`git bisect` over `crates/nord-sharc` ends at `6439abad3` (PR 1160, the 214xx circular-buffer rule). `sharc-fx` never sets `Core::sharc_plus`, so it ran this SHARC+ image with the 214xx rule. The later `MODE1` / `MODE2` / `PCSTK` change (PR 1221) is not the cause: it merged after the break.

## The three rules

The tap lists step `I2` by words such as `0xC0000C56` with `CBUFEN` set (`B = 0x08020000`, `L = 0x5000`).

| Rule | Step `0x08022906 + 0xC0000C56` | Impulse of types 2..11 | Committed CSVs |
|---|---|---|---|
| 214xx (`sharc-fx` on `main` before this note) | `0xFFFFFFFF`: the sum stays below zero (D1160) | silent | no row matches |
| SHARC+ signed (D1110, ADSP-21571 simulator) | `0xC802855C` | sounds | no row matches |
| unsigned 32-bit (the model before D1110) | `0xC802355C` | sounds | all 40 rows match |

Turning each other SHARC+ rule of the model off, one at a time, changed nothing for type 2: only the bounds rule matters here.

`sharc-fx --cb-unsigned32` selects the third rule. `fx_rvbmulti.py` and `fx_rvbmulti_check.py` pass it, so the oracle reproduces the pins again. The default of `sharc-fx` and of `Core` does not change.

`sharc-fxlive` (live FX chain, `tools/fx_vs_oracle.py`) had the same break: it runs the image without `sharc_plus`, so since D1160 the oracle of `RVBM-2` .. `RVBM-11` was silent. It takes the same `--cb-unsigned32`, which `fx_vs_oracle.py` passes for those families only, and their rows of `data/fx-vs-oracle.csv` reproduce again.

## How much the SHARC+ rule would change the reverb

`sharc-fx` with `sharc_plus` against the same binary with unsigned bounds, 12,000 calls per case:

| Input | Level of the difference against the unsigned-rule output (RMS) |
|---|---|
| impulse, amount 127 | -5.0 to -5.4 dB |
| noise, amount 63 | -12.5 to -18.0 dB |

The overall level moves by less than 1 dB; the taps differ. This is audible.

## Implications

- The index arithmetic of the native multi-tap reverb is not the one the ADSP-21571 simulator shows. Its parity claim holds against the unsigned rule only.
- What the chip reads through a flagged address is still not decidable on the simulator (the load stalls it; bean `ns4-xawx`), and the model reads zero there. So the signed rule alone does not prove what the hardware sounds like.

## Follow-ups

- Done as an opt-in (2026-12-22, D1243): see below. Still open: whether it becomes the default, which needs a hardware capture or a silicon test of the flagged loads (D22).
- The two-type reverb (`fx_rvb*` tools, types 0 and 1) was not re-run under each rule.

## The signed rule in the native port (opt-in, D1243)

- `--fx-reverb-sharc-bounds` against `sharc-fx --sharc-plus`: every output word equal, 20 cases of 3,600 calls and 20 of 30,000 (`tests_fw_rvbm_signed.rs`).
- The signed rule reaches past the 0x5000 words of the line. With the line window ending there the port differs from the oracle from call 11,312 of type 2 noise (peak difference 0.013 on a 0.25 signal); 4 more words are enough, 0x40 are mapped. In the oracle those words are ordinary memory. On the chip `0x0802_5000` is where the next unit's line starts, so the units may disturb each other there (not modelled).
- Factory programs, one note, 4 s, difference RMS against the default render: Cathedral Pipes -23.8 dB, Piano Room -30.6 dB, Ballad Layer Whl -38.9 dB. Levels move by 0.01 dB at most.
- `render_hash` is unchanged with the switch off.

## The pointer words: the flagged steps are a capture artefact

Checked 2026-12-23. The 18 list pointer words of a type block are `n + [obj + 0x38] / 4` (or its negative). `fx-type-words.csv` was captured with the field 0, which left a saturated term in them: the `0xC000_xxxx` and `0x3FFF_xxxx` words above. The machine installs `[obj + 0x34] = 0xC44` and `[obj + 0x38] = 0x5000 << 1` ([lle-program-reverb](lle-program-reverb.md) s6).

| Check | Result |
|---|---|
| `tools/fx_rvb_tap_probe.py` (installed values) against a full boot (`lle_golden --scenario pno-key` with `NS4_LLE_BOOT_POOLS=1`, `NS4_LLE_FX_INSTALL=2600,50`, `NS4_LLE_FX_EDIT=1BA=t`, `NS4_LLE_DM_DUMP=fx2:94384:64`, t = 2, 7, 10) | all 41 compared words equal; the committed block differs in 18 |
| Feedback and filter words of type 10 in the same boot (`DM 0xC1A2D ..`) | equal to the port's |
| `sharc-fx` on the firmware words, 214xx, unsigned and SHARC+ rules (types 2..5, 7..11) | identical output: no access leaves the line, so the rule question above does not apply |

Effect on an impulse at amount 127 (`sharc-fx`, Schroeder slope -5 to -35 dB), EMPIRICAL:

| Type | Captured words | Firmware words |
|---|---|---|
| 2 | 0.63 s | 0.79 s |
| 4 | 0.84 s | 1.37 s |
| 8 | 1.36 s | 8.1 s |
| 10 | 1.36 s | 18 s (extrapolated from 12 s) |

The level of the same responses rises by 6 to 15 dB.

**Open:** the ARM routine holds a table of 0.58 to 1.42 s ([reverb-leftovers](reverb-leftovers.md)) read as T60 per size. The captured words happen to follow it and the firmware words do not, so what that table means is not settled. No hardware tail clip was compared.

**How far the boot goes.** It is the LLE's ARM emulator, which [reverb-lle-vs-port](reverb-lle-vs-port.md) already compared for type 8: it rules out a probe mistake, not an input that both emulators lack. What argues for the firmware words independently is the captured set itself: its flagged steps leave the delay line, a load ADI's anomaly 20000083 calls undefined and the 21571 simulator stalls on, so a running unit is unlikely to execute them (inference, not a hardware check).

In the port: `FirmwareFx::reverb_ring_words` (`--fx-reverb-ring-words`, default off when this was written; on by default since, `--legacy-reverb-ring-words` restores the captured words) with the words of [data/fx-reverb-tapprobe-lines.csv](data/fx-reverb-tapprobe-lines.csv) ([reverb-lle-vs-port](reverb-lle-vs-port.md), which also finds the LLE tail long on the large types); 3,600 and 30,000 call fingerprints against the oracle in `tests_fw_rvbm_ring.rs`.

## The manuals on the flagged addresses

Checked 2026-12-23. The SHARC+ Core Programming Reference (rev 1.5) does not define bits 31:30 of a DAG address as flags (wrap equations p. 6-25, "modify value must be less than the length" p. 6-26). ADI anomaly 20000083 (NR004534, ADSP-2157x) calls an index that lands in another memory region after the modify expected misbehaviour, with no defined result. A probe on the ADSP-21573 functional simulator read zero through `0xC802_355C`, `0xC802_855C` and `0x4802_355C`: no alias of the line.

## The two word sets against the demo video

`tools/emu_vs_hw.py --confirmed-only` over the 26 segments of `docs/research/data/emu_vs_hw_segments.json`, each rendered with the segment's default flags and again with `--fx-reverb-ring-words` added (2026-12-23). Video, events and WAVs stay local.

| Measure | Segments that differ | Firmware words closer | Captured words closer or as close |
|---|---:|---:|---:|
| T60 after a release | 9 | 7 | 2 |
| Release level | 16 | 13 | 3 |
| Overall spectral score | 16 | 7 | 9 |

The video tails are longer than the emulator's in most of these segments, so any longer reverb moves closer. It is a performance with overlapping notes, lossy audio and unknown knob moves. The result does not contradict the firmware words and does not prove them. No default changes (D22). Individual rows disagree: "Smooth Lead" measures 1.4 s on the video, 0.9 s with the captured words and 3.3 s with the firmware words.

## Size over the factory programs, and which rule is right (2026-12-27)

Sources (local): OS v1.66 update file, its images, the factory bank, `lle_golden`, `lle_census_native`. EMPIRICAL where a level is given.

**Which rule.** The signed compare. The FX chips are SHARC+ parts and the rule matches the ADSP-21571 simulator in 400 of 400 probes ([D1110](../decisions/D1110-sharc-plus-circular-buffer-bounds-are-signed-compares.md)); the LLE runs its FX cores with it (`sharc_plus`, `crates/nord-lle/src/load/mod.rs`). Unsigned was what the model did before D1110.

**It does not matter under the words the firmware sends.** The two rules differ only when a tap steps out of the line, which only the captured words do.

| Check | Result |
|---|---|
| Port, all 10 types x 3 colours, 14,000 calls of noise, firmware words | signed and unsigned output identical (`the_bounds_rule_is_inert_under_the_firmware_words`; the captured words differ on every type) |
| LLE, type edit 2 to 11, tap block of all five FX core 1 units (`lle_golden`, `NS4_LLE_DM_DUMP=fx1:94384:215`, boot pools served) | the 31 pointer words equal the port's Normal colour words on every type and unit; no flagged word |
| Native, 384 factory programs, note 60, 2 s, `--fx-reverb-sharc-bounds` against the default | **384 byte identical** |
| The same with `--legacy-reverb-ring-words` on both sides | 317 differ, 67 identical: difference RMS against the render median -33.2 dB, above -30 dB on 99, above -20 dB on 13, above -10 dB on 1 (`Sine Rain Pad`, -6.6 dB); level moves 0.55 dB at most |

So the "size" of the rule is zero in the default sound. The census figure of 325 programs counts the programs with a multi-tap reverb, not programs the rule changes today. Against the LLE, which has the chip's rule and the firmware's words, turning the switch on can neither close nor open a gap.

**Recommendation: do not flip.** It would change no default render. Its only effect would be on `--legacy-reverb-ring-words`, an opt-out that should keep restoring the old sound. The switch can stay as it is, and the item can leave the list of open differences.

Limits: native renders use the Normal and program colours as stored; the LLE dump covered the Normal colour only; no hardware capture.

