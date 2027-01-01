# Research: Nord Stage 4 Mainboard & Panel Photo Analysis

- **Checked date:** 2026-11-10; further readings 2026-12-30 and 2026-12-31
- **Sources (local, git-ignored):** `.reference/mainboard/*.webp` (5 repair-post photos, third-party images, not redistributed); further third-party photos shared in chat (2026-12-30 and 2026-12-31, not committed); `.reference/11870-Lg.jpg`, `.reference/12916-Lg.jpg` (Syntaur listing, Stage 3-family).
- **Question:** What silicon and controls does a real Nord Stage 4 contain?

## 1. Board identification

| Marking | Where | Meaning |
|---|---|---|
| `Nord Stage 4 Main Vers 0.9 CLA45D` | Main board silkscreen | Stage 4 main board revision 0.9 |
| `Moderkort NS4 0.95 DS40095` | Main board label (`Moderkort` = mainboard) | Production label, v0.95 |
| `NORD STAGE 4 Panel 1 Rev B Ver 1.4` | Lower panel board | Drawbars, 2 sliders, OLED, encoder, buttons |
| `NORD STAGE 4 Panel 2 Rev B Version 1.3` | Upper panel board | ~20 encoders, OLED, buttons |
| `Moderkort NS3.2.15`, `NORD STAGE 3SW Panel 1` | `11870-Lg.jpg`, `12916-Lg.jpg` | **Stage 3-family**, not Stage 4 |

## 2. Main board silicon

| Item | Evidence | Confidence |
|---|---|---|
| TI `AM1705DPTP4` (ARM926EJ-S, 176-pin HLQFP, no DSP core) | Legible package marking | High |
| ≥ 4 Analog Devices QFP DSPs | `ANALOG DEVICES` legible on Stage 4 photo (`657785317_*.webp`); on sibling `NP4 Main v 0.72` (`c0840e60-74b3-11eb-baf8-a528ac652aed.jpg`) paired with `AM1705DPTP4`, chips read `ADSP-21489 KSWZ-4B` (`#1823`, `4259498.1B-0.2`, 400 MHz SHARC®, 176-LQFP) | Medium on NS4 (High on NP4) |
| 1 large central QFP | `SHARC` logo, part number illegible ([sharc-chip-identity](sharc-chip-identity.md) section 3) | High (logo only) |
| 8 + 2 memory ICs | Visual only; see the 2026-12-31 flash readings below | Low (type unknown) |
| Buck-converter + trimpot mods on 3 DSPs (4 in the 2026-12-30 photos) | Wired on, non-stock | High (repair mod) |

### Further readings (2026-12-30)

From photos of a `Moderkort NS4 0.95` board shared by the owner (third party, not committed). They add to [sharc-chip-identity](sharc-chip-identity.md) section 3, which already reads `ADSP-21571` (grade `-4`) on one package.

| Item | Reading | Confidence |
|---|---|---|
| Small BGA next to the AM1705 | Micron logo, `D9NNB`; first line `4XG12` as read by the owner, `HXG12` in `sharc-chip-identity.md` (same photo set, not resolved) | `D9NNB`: high. Part: ASSUMED SDRAM (the AM1705 maps external SDRAM at `0xC0000000`, [feasibility](1to1-emulation-feasibility.md)). [Arrow's FBGA list](http://static6.arrow.com/aropdfconversion/3586d2f02ff8bdf3c705c1963408382dfa8a3528/fbga-microntechnologyinc..pdf) was reported by a web search as mapping `D9NNB` to `MT48LC16M16A2B4-6A:G`, and [Preduo's list](https://www.preduo.com/part-number-list/micron-part-number-list) to a NAND part; neither page was opened or checked with Micron. A Stage 3 board carries `48LC16M16A2 -6A` ([more-recordings](more-recordings.md)) |
| Crystals | One next to the AM1705 (`Y1`), `Y2` in the audio section, a third can near it; no frequency legible | Positions: medium |
| Converters | TSSOP parts below the output filters may be the DACs. Superseded 2026-12-31: `U81`, `U82` read `4392KZZ` (below) | ASSUMED (position only) |

### Further readings (2026-12-31)

From 8 third-party photos the owner shared in chat (not committed). The orchestrating session read the markings; the photos were not re-read for this note. A marking identifies a part. It is not a measurement of how the board drives it.

| Refdes | Marking | Identification | Confidence |
|---|---|---|---|
| `U81`, `U82` | TSSOP-20, Cirrus logo, `4392KZZ` / `GX1D2220`, next to the output filters | Cirrus Logic `CS4392-KZZ` stereo DAC: two seen, so four channels. The total on the board is not established | Part: high (marking) |
| `U7`, `U8`, `U9`, `U11`, `U66`, `U67`, `U68`, `U71`, at least one more partly in frame | BGA, `SPANSION` / `GL02GS11FHI01` / `221BB555 C` / `THA`, lot lines `6HW8RR`, `RS`, `RT`, `SV` | 2 Gbit (256 MiB) parallel NOR, `S70GL02GS`. The total on the board is not established | Part: high (marking and datasheet) |
| beside the flash | `LVC374A` (date `TXD142D`), one `LVC138A` | 8-bit latches and a 3-to-8 decoder. Use (address latching, chip selects) ASSUMED, not traced | Parts: high |
| `U4` | `ANALOG DEVICES ADSP-21571 KSWZ-4`, `5928034.1-0.0`, `#2233` | ADSP-21571, grade `-4`. One package photographed | High for this package |
| `U3` | `ADSP-21489 KSWZ-4B`, `5890487.1B-0.2`, `#2232` | ADSP-21489, grade `-4`. One package photographed | High for this package |
| `U57` | `LVC14A` | Hex inverter | High |
| `Y2` | 4-pad black package with a pin-1 dot next to `U57`, `F17` next to it. Read as `B1IBL` by the owner, `8118L` by the orchestrating session | Not identified, no frequency readable | Marking: low |
| `Y1` | small gold-lid 4-pad can just below the `AM1705`, toward the SHARC side (earlier photos, below) | Crystal, marking unreadable | Position: medium |

`Y2` hypothesis, unconfirmed: a MEMS oscillator. The [SiTime SiT8208 datasheet](https://www.sitime.com/datasheet/sit8208) (Rev. 1.02, note 9) gives a top mark of `YXXXX` (origin character, then a four-character lot number) with no frequency, on 4-pad packages including 2520. `B1IBL` has five characters. That fit does not identify the maker or the part, and the package size was not measured. If it holds, the frequency cannot be read from the marking.

Public datasheets (checked 2026-12-31):

- [CS4392, DS459F1](https://cirrus.com/docs/ds/cs4392-datasheet.pdf): stereo, 24-bit, 4 to 192 kHz, 114 dB dynamic range (A-weighted, typical), -100 dB THD+N, single +5 V analog supply, **differential voltage outputs** (0.99 x `VA` Vpp typical), serial formats left-justified, I2S and right-justified (no TDM). Package 20-pin TSSOP. F1 lists the order code as `CS4392K-KZZ`, [revision PP3](https://datasheet.chipsmall.com/CS4392-KZZR/409055.pdf) as `CS4392-KZZ` (lead free). The [Cirrus product page](https://cirrus.com/products/cs4392) marks the part not recommended for new designs.
- [S70GL02GS, Cypress 001-98296 Rev. J](https://www.farnell.com/datasheets/2785311.pdf): 128M x 16, two S29GL01GS dies behind one chip select, 110 ns (`11`), 64-ball fortified BGA 13 x 11 mm (`F`), Pb-free (`H`), industrial (`I`), model `01`. The BGA marking omits the leading `S70`, which matches `GL02GS11FHI01`.

Two earlier third-party photos (whole boards, and a main board close-up of another unit; not committed), read by the orchestrating session: the whole-board view shows 8 square memory packages in a 2 x 4 block and 3 to 4 more in the column with the `Dumpad OK` label (one or two hidden under it). Their markings are not readable there.

**Estimate, not a count:** if all of them are `S70GL02GS`, there are 11 or 12 parts of 256 MiB, 2.75 to 3 GiB. The number fitted, their type and their use (piano, sample, firmware) are not established.

Chip count and the five images: see [sharc-chip-identity.md](sharc-chip-identity.md). DSP partitioning is treated as high-level emulation ([D2](../decisions/D002-high-level-dsp-emulation-over-low-level-sharc-instruction.md)), so this blocks no phase.

## 3. Panel inventory (feeds [visual-style-and-panel.md](../specs/visual-style-and-panel.md))

- Panel 1: 9 drawbar sliders with LED ladders, 2 additional sliders with LED ladders, OLED, 1 push encoder, button matrix, red Shift-style button.
- Panel 2: ~20 rotary encoders with LED rings, OLED, large button/LED groups.

## 4. Next evidence to find

- FCC filing for Clavia (internal photos).
- Zoomed photos of: the crystal tops (`Y1`, `Y2`), the remaining DSPs, the whole flash bank and any further `4392` packages.
- AM1705 datasheet: TI SPRS657.

## 5. Implications and follow-ups

- The DAC is a voltage-output part, so notes that assume a current output (PCM1791A) do not apply. `crates/nord-core/src/fx/master.rs` and `docs/ROADMAP.md` still name PCM1791A: follow-up with the code change.
- Open: analog stage, dBu per DAC fraction and crystal frequencies (OQ45), flash count and use.

## 6. Service manual sources

- `pdf-nord-stage-3-service-manual-overview_compress.pdf` is byte-identical (same SHA-256) to `785351857-Nord-Stage-Service-Manual-v1-1.pdf`: it is the **original Nord Stage** manual (rev 1.1), not Stage 3.
- `pdf-nord-stage-2-service-guide-overview_compress.pdf` (NS2) and `pdf-nord-electro-2-service-manual_compress.pdf` are genuine but cover older hardware; use only for architecture lineage, not Stage 4 facts.

## 7. Acknowledgements

Thanks to Paulo, of AudioCareCampinas, for the mainboard photos.
