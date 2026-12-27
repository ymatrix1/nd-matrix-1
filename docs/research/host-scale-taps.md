# Host-scale taps per engine: what the layer level does to the chain taps (bean ns4-7d2q)

- **Checked:** 2026-12-07
- **Sources (local, never committed):** the 384-program chain census and native renders of [chain-tap-census](chain-tap-census.md) (`chain.jsonl`, `expect.jsonl`, `wav/`), `tools/census_level_law.py` (new, 6 tests), `docs/research/synth-layer-level-law.md`, `smp-bus-tap.md`, `arm-dsp-live-link-synth.md`.
- **Question:** can the PNO core 2, SMP and SY taps be put on the host scale of the PNO core 1 lane by applying the program's layer level (the post layer gain word, before FX), and is the held-window median gap then within a 6 dB spread? (causes 1, 3, 6, 7, 10 of the census)

Tags: **EMPIRICAL** (one run per program, key 60 velocity 100, the census inputs; no new live run).

## 1. Short answer

**No tap became host scale in this session.** The layer level (firmware word `(v / 127)^2`, VERIFIED D87, times the key zone gain) applied to the existing taps does not make any of them host scale: PNO core 2 and SY stay at SD 7 to 11 dB and corr 0.0 to 0.2; only the SMP ring improves a little (SD 4.3 to 4.1 dB, corr 0.4 to 0.5, still under 0.7). So the missing scale is not the layer gain alone. The harness gained an opt-in `--bus-layers` run (SMP layer bus taps, `tools/smp_bus_levels.py`); the layer A census is section 5 (2026-12-26): not host scale either.

Gap = tap peak in DAC terms (`x + 6.02 dB`; **exception: the SMP ring peak is compared as read, in ring scale, without the offset**) minus the native peak in the held window 0.0875 to 0.2375 s. "Corr" is the correlation of the tap (law applied) with the native held peak, both in dB. Host scale needs SD < 6 dB **and** corr >= 0.7 (a saturated tap has a small spread and no level).

| Tap | Law | n | Median gap dB | SD dB | 5 % .. 95 % dB | Corr | Host scale |
|---|---|---|---|---|---|---|---|
| PNO core 1 lane (organ) | none | 26 | +2.1 | 4.9 | -12.2 .. +7.1 | 0.7 | yes (the reference) |
| PNO core 2 voice window | none | 159 | +16.7 | 10.2 | +3.7 .. +38.3 | 0.2 | no |
| PNO core 2 voice window | x layer level | 159 | +17.6 | 10.7 | +2.0 .. +39.4 | 0.2 | no |
| PNO core 2 voice window | x level^2 | 159 | +14.2 | 11.3 | -2.9 .. +38.3 | 0.2 | no |
| SMP ring (layer A) | none | 108 | -3.9 | 4.3 | -11.0 .. +4.3 | 0.4 | no |
| SMP ring | x level (layer A) | 108 | -4.5 | 4.1 | -11.1 .. +2.5 | 0.5 | no |
| SMP ring | x level^2 (layer A) | 108 | -4.8 | 4.1 | -11.5 .. +1.5 | 0.5 | no |
| SY ring | none | 83 | +3.7 | 5.7 | -5.6 .. +14.8 | 0.2 | no |
| SY ring | x level, x level^2 | 83 | +6.5 / +4.0 | 7.1 / 7.0 | -5.0 .. +20.0 | 0.0 | no |

Only programs with a held native window and a sounding tap count. Layers: scene I, key zone gain > 0 and level > 0 (`program_expect.py`).

## 2. Per tap

| Tap | Finding | Why it is not host scale | What it needs |
|---|---|---|---|
| (a) SY ring | **Not saturation: a stalled voice.** Live run of Hybrid Str Whl (key 60, 1,500 ticks, `--return-path`, 2026-12-07): voice 0 reaches the playing state `0x1C0851` at tick 901 and stays, 1,627 audible ticks, ring peak 0.05394, RMS 0.0430 (a flat level, not a waveform), but the step word `DM(0x9242D)` stays 0 and `source_frames` is 0.0, so the voice re-reads one source frame. 77 of the 98 nonzero SY peaks carry the same 0.053942 (observed programs only; the step word was read live in one program, Hybrid Str Whl, and the 77 equal peaks are the evidence for the rest, ASSUMED) | in the 77 observed programs the tap holds the same DC value of the stalled voice (the other 21 nonzero peaks differ and are not explained here): no program level, no sample level seen. A pre-clamp word would probably read the same DC (ASSUMED, not measured) | the writer of the pitch table entry `e` (OQ22, [sy-pitch-entry-writer](sy-pitch-entry-writer.md): 0 writes found, the ARM fills it on hardware; the `sy-pitch-e` work); until the step word is nonzero no SY tap can be host scale. [sy-live-chip](sy-live-chip.md) s4 recorded the same 0 step word for Choir. Not done |
| (b) PNO core 2 after the layer gain | the voice window `0xC1F89` is the synth voice record; the layer gain lives in the FX core (rows 17..19, `synth-layer-level-law.md` s3), not in PNO core 2, and the FX unit is not a live chip in the harness. The layer word applied offline (above) does not help: SD 10 to 11 dB, corr 0.2, also for the 48 single layer, no arp programs (SD 10.4) | the 10 dB spread is not the layer level: amp envelope shape, velocity and filter state between the voice record and the output, plus the three synth layers sharing one record | a live FX core 1 chip behind PNO core 2 (`sharc-fxlive` exists; the FX chain is the work of `lle-fx-chain`, PR #808, not touched here) and a tap on its post-gain bus |
| (c) SMP with the program level | the ring is layer A before the chain and only the first ~2,300 frames (53 ms, `smp-bus-tap.md` s4); with the layer A level law the SD drops a little (4.3 to 4.1) and the correlation rises from 0.4 to 0.5, still under 0.7 | the program level is not what separates the programs; the native side has the piano timbre chain and velocity | the SMP bus tap over the whole note (`--bus-tap`; today one run per program and layer) |
| (d) layer B and mixed engines | not measured here: layer B needs one run per bus address (`rec[-18]`, `smp-bus-tap.md` s5) and the mixed programs a common post gain bus | | a harness change in `program_rank_chain.py` to run the `B` bus tap per layer; hours of CPU per census (about 3 min per piano program) |

Other beans: the 7 SAMPLE programs with a silent SY ring (`ns4-ciwx`) and the 5 wavetable programs at +14 dBFS (`ns4-8lfz`) are unchanged by this note: no new tap exists to report on them.

## 2b. SMP layer bus tap pilot (opt-in `--bus-layers`, 2026-12-07)

New: `program_rank_chain.py --bus-layers` adds one live run per program with the layer bus tap (`--bus-tap ADDR --bus-side`, held 6,500 ticks) and stores `bus` = `tools/smp_bus_levels.py` levels (mono, onset, held window 0.0875 to 0.2375 s). Default census unchanged. Tests: `test_smp_bus_levels.py` (5), `test_program_rank_chain.py` (2 new).

Pilot: 12 piano programs with layer A (7 single layer, 5 two layer), run with 3,000 ticks (5,968 frames, held window cut at 0.137 s); two programs repeated with 6,500 ticks (12,298 frames, full window): RMS within 1 dB of the short run. The pilot windows were partial (the held window ended at 0.137 s, not 0.2375 s); `bus_levels` now returns no held fields unless the capture covers the full window, so a rerun at 6,500 ticks is required for a clean table. Gap = tap minus native held level, in the ring scale (no DAC offset; the SMP ring itself is ring scale, not DAC, and the census compared it unshifted: ASSUMED) and with the DAC convention (+6.02 dB, `x` to DAC):

| Tap | n | Median gap dB | SD dB | Min .. max |
|---|---|---|---|---|
| ring peak (layer A, existing) | 12 | -4.6 | 2.0 | -8.3 .. -1.7 |
| bus peak (layer A) | 12 | -6.5 | 2.7 | -9.8 .. -0.8 |
| bus RMS (layer A) | 12 | -6.3 (**-0.3 with +6.02 DAC**) | 2.8 | -10.5 .. -2.3 |
| bus RMS x level^2 | 12 | -7.7 | 3.7 | -15.9 .. -2.6 |

Reading (EMPIRICAL, n = 12, levels 0.88 to 1.0 in most): the layer A bus is no tighter than the ring and is not improved by the program level (the 12 are near full level, so this is weak evidence for the law); its median offset to the native render is about 6 dB, which the DAC convention (`+6.02 dB`) takes to -0.3 dB. So the SMP bus is plausibly the host word of layer A before the FX; the SD of 2.8 dB is under 6 dB, but 12 programs cannot give a correlation or a verdict. **Layer B: not measurable.** The bus `0x9405A` is silent on all 5 two-layer programs: `arm_piano_bind.active_layer` binds one piano layer (the first enabled), so layer B of an A+B program never plays. `piano_layers` therefore runs only the bound layer (A, else B). The two-layer bind probe exists (section 2c: both layers bind and send descriptors), but the single-image flash blocks a layer B measurement.

Run since (section 5). Then planned: run `--bus-layers` over the 152 layer A programs (about 6 min per program with the census run, 8 workers, about 2 h) and read the spread and correlation. `census_tap_gap.py` does not read `rec["bus"]` yet (it reads the ring taps only): the bus levels sit in `chain.jsonl` under `bus` and need a reader before the verdict can be tabulated. Then layer B for (d) after `ns4-veju`.

## 2c. Two-layer bind probe (opt-in `--piano-bind-b`, 2026-12-07)

`arm_dsp_live.py --piano-bind-b` binds piano layer B (core 2, entry 2) next to layer A (core 0, entry 1) with the real loader (`arm_piano_bind.bind_pianos`) and watches layer B's stroke descriptors with a passive feed (`NullLink`, nothing placed). Piano Room (Bank B, A = Bambino Upright Med, B = Amber Upright XL), key 60, 3,000 ticks:

| Check | Result | Tag |
|---|---|---|
| Both layers bound | status 0 / 0, pool objects on core 0 and core 2 | EMPIRICAL (1 program) |
| SMP key messages in the key phase | 994 (about 495 with layer A only in the census) | EMPIRICAL |
| Layer A descriptors | 3, `law_ok` 3 | EMPIRICAL |
| Layer B descriptors (frame counts of the B file's strokes 586, 577, 593) | 3, `law_ok` 3 | EMPIRICAL |
| `rec[-11]` (directory index) of A and of B | **both 28271** | EMPIRICAL |
| Lookup record word 2 set to `1000 * entry` | `rec[-11]` unchanged (28271): not the source | EMPIRICAL (1 run) |

Reading: the ARM side is ready (the firmware starts layer B voices and sends descriptors for the B file). What blocks a layer B bus tap is the flash: `sharc-live` holds one image with one base (`SmpFlash`, `F REC11`), and both layers ask for directory index 28271, so one flash cannot serve two different files. Two changes are needed, neither done: (1) a distinct directory index per sound (see the paragraph below: it is not an input of the stub), (2) a multi-image `SmpFlash` (`L` per file, `F REC11 SLOT`) in `crates/nord-sharc`. Until then layer B voices read layer A's file and the layer B bus carries garbage; the census therefore still runs the bound layer only (`piano_layers`).

**Where 28271 comes from (searched, not found).** Rejected by runs (Piano Room, `--piano-bind-b`, rec11 of A and B stayed 28271): word 2 of the lookup record (`1000 * entry`), all three spare words of the lookup record (`1000 * entry` each), header bytes 10 and 11 of the device image (B set to 32367). Rejected by search: no stroke record of the two `.npno` files holds it (the big-endian halfword `0x6E6F` is only in the file header at `0x0A`, outside the stroke table `0x756`); the firmware image holds it as 12 aligned words, all inside text strings (no code constant, no `movw`). A memory scan after both loads finds 40 words equal to 28271 in the heap (`0x90C03D44 ..`, `0x90C32AEC ..`, a dense array): state the ARM has before any sound is loaded; the exact LLE with the real library reads the same value (`a52-library-bind.md`). Reading (ASSUMED): `rec[-11]` is the directory index from the ARM's own flash file system tables, which the stub harness leaves in their reset state, so every sound gets one value. The route to a per-sound index is the FFS mount of D298 (`crates/nord-lle/tests/ffs_mount_smp.rs`, merged PR 874) in the exact LLE, not the Python stub library.

**FFS mount route checked (2026-12-07): not usable yet.** [ffs-mount](ffs-mount.md) s4 and bean `ns4-veju` (open): with the mount the firmware's list and select are reached, but the load op `0xC00C0444` is not called (empty pool at `[core + 0x14]`), so no (page, position) pair reaches the SMP and not even layer A plays in the exact LLE. Layer B bus levels therefore wait for `ns4-veju` (firmware-driven piano load), after which each mounted file has its own directory index from the file system.

## 3. What this does not claim

The conclusion is about the layer level law only. It does not say a host-scale tap for synth or sample is impossible: the FX input bus is the expected place and was not read. The native side is the checkout default render (not `--firmware-all`). One note, one velocity. The thresholds (SD 6 dB, corr 0.7) are conventions of the tool (ASSUMED).

## Implications and follow-ups

- Do not spend a census rerun on layer-level taps: the offline test shows they cannot reach host scale.
- Next real step, one session each (SMP part: section 2b): (1) SY: first a nonzero step word (pitch entry `e`, OQ22, sy-pitch-e), then a post-gain tap; a pre-clamp tap alone is moot; (2) run `sharc-fxlive` behind PNO core 2 and read the post-gain bus, or take the layer rows 17..19 of FX core 1 at the hand-over; (3) SMP bus tap for layer A and B in `program_rank_chain.py`.
- Bean `ns4-7d2q` stays open with this note as its first result; [OQ24](../OPEN-QUESTIONS.md) is unchanged.

## Reproduce

```bash
PYTHONPATH=tools python tools/census_level_law.py --chain chain/chain.jsonl --expect expect.jsonl --wav-dir wav
# inputs as in chain-tap-census.md (Reproduce)
```

## 4. The host buffer as the tap (2026-12-26)

The full-sound census reads the LLE host buffer, and for piano-only programs the SMP layer bus (`--smp-bus-tap`). So it repeats the host-scale test on a different oracle from section 2b, over more programs: [census-families-2026-12-26](census-families-2026-12-26.md) data, `tools/lle_census_families.py`. Effects on, held window of the census, gap = native minus oracle. Bounds as in section 1 (SD under 6 dB and correlation of at least 0.7, **ASSUMED**). Sets of fewer than 5 programs are left out. **EMPIRICAL**.

| Oracle | Engines | Programs | Median gap dB | SD dB | Correlation | Within bounds |
|---|---|---:|---:|---:|---:|---|
| firmware routing | synth | 115 | 10.5 | 7.9 | 0.53 | no |
| SMP bus tap | piano | 79 | 1.0 | 3.7 | 0.60 | no |
| firmware routing | sample | 57 | 8.5 | 3.5 | 0.87 | yes |
| firmware routing | piano+synth | 44 | 12.0 | 6.4 | 0.88 | no |
| firmware routing | synth+sample | 23 | 12.4 | 5.5 | 0.64 | no |
| firmware routing | organ | 23 | 6.1 | 4.4 | 0.86 | yes |
| firmware routing | piano+sample | 14 | 9.7 | 2.5 | 0.95 | yes |
| firmware routing | piano+synth+sample | 6 | 8.8 | 4.3 | 0.89 | yes |
| firmware routing | organ+sample | 6 | 10.1 | 3.9 | 0.84 | yes |

- The spread mixes the tap's scale with native faults, so `no` for synth does not show a tap fault.
- The piano SD (3.7 dB) is inside the bound; its correlation is not (0.60). The piano programs are near one level, which lowers a correlation (**ASSUMED**).
- A mixed program with a piano is compared without the piano.
- This does not run `--bus-layers` and says nothing about the SY or PNO core 2 chain taps, or layer B. Bean `ns4-7d2q` stays open.

## 5. The full layer A bus census (2026-12-26, bean ns4-7d2q)

OS v1.66, `main` at `aae1aef4`, local images and factory backup. Every factory program whose bound piano layer is a sounding layer A: one `sharc-live` bus tap run (`0x9404E`, 6,500 ticks) and one `ns4 render-patch` of the whole program, held window of section 1 on both. Numbers: [data/smp-bus-layer-a-census.csv](data/smp-bus-layer-a-census.csv). Gap = native minus bus in DAC terms (`bus + 6.02 dB`, **ASSUMED**). **EMPIRICAL**, one run each.

| Set | n | Median gap dB | SD dB | 5 % .. 95 % dB | Correlation | Peak gap median / SD dB |
|---|---:|---:|---:|---|---:|---|
| All | 150 | -5.14 | 4.39 | -11.5 .. +1.5 | 0.40 | -4.6 / 4.2 |
| Piano layers only | 83 | -5.30 | 3.52 | -11.5 .. -0.9 | 0.59 | -4.6 / 3.6 |
| One piano layer, nothing else | 69 | -5.38 | 3.50 | -11.6 .. -0.9 | 0.63 | -4.7 / 3.7 |

- **Not host scale** by the bounds of section 1: the SD is inside (under 6 dB), the correlation is not (0.7). Same verdict as section 4 from the other oracle.
- Read in ring scale (no 6.02 dB) the piano-only median is +0.7 dB. The pilot of section 2b found -0.3 dB **with** the offset on 12 programs. Which scale is right is not settled, and the change between the two runs is not explained (the native renderer moved in between; not checked).
- The bus is before the rocker filter ([smp-iir-accelerator](smp-iir-accelerator.md) s3) and before effects. The native side has both, and all layers in the "All" row.
- Widest piano-only cases below the median (native much quieter than the bus): `Clean Marimba AT` -16.0, `Stereo Wah Clav` -13.1, `Spin Wurly II` -12.0 dB. No cause was looked for.
- Layer B is still not measured (section 2c).

```bash
uv run python tools/program_expect.py --programs PROGRAMS --ns4 target/release/ns4 --key 60 --out expect.jsonl
uv run --with unicorn --with capstone python tools/smp_bus_levels.py --programs PROGRAMS --expect expect.jsonl \
  --ns4 target/release/ns4 --backup B.ns4b --fw-dir target/fw_unpacked --eeprom eeprom.bin \
  --live target/release/sharc-live --smp smp.bin --out OUT --workers 4
```

About 2.3 hours on 4 cores. `eeprom.bin` as in [golden-audio](golden-audio.md), `smp.bin` = `SMP/core1_sram.bin` of the image directory.

## 6. A cause per program (2026-12-27, bean ns4-7d2q)

- **Checked:** 2026-12-27, OS v1.66, `sharc-live` and native renders from this branch @ `1ca5a25f` (`main` of 2026-12-26 merged).
- **Sources (local, never committed):** the factory bank and OS images; `tools/program_rank_chain.py`, `ns4 render-patch`, `tools/census_tap_causes.py`. Data (numbers and program names only, D20, D128): [chain-tap-causes.csv](data/chain-tap-causes.csv) (384 rows, with each program's selected tap and level).
- **Question:** which census cause applies to each program, and what do the ring taps read today?

### 6.1 What was run

| Part | Coverage |
|---|---|
| Ring taps (PNO 1, PNO 2, SMP, SY) | **all 384 programs, fresh output, 0 failed**; the 113 sample programs also with the return path; arp programs held 15,000 ticks |
| Native renders | all 384; the 31 arp programs a second time with a 30,000 frame hold |

The layer A bus is section 5; a second, separate run of it gave the same spread and correlation for the piano-only sets.

Against the census of 2026-12-23 ([chain-tap-census.csv](data/chain-tap-census.csv)), the selected tap of 374 programs reads within 0.1 dB. The other 10 are all PNO 2 taps of wavetable and SUPER programs:

| Program | 2026-12-23 dBFS | now |
|---|---:|---:|
| Dance Lead | +14.9 | -5.1 |
| Gravity Whl | +14.9 | -2.2 |
| Shiny Synth Keys | +14.9 | +2.4 |
| Super Org Punch | +14.7 | -5.3 |
| Scream Lead AT | +14.2 | -13.7 |
| 70s CP Strings | +13.5 | -5.3 |
| 90s Organ | +10.1 | -4.1 |
| Broken Chip | +9.5 | -4.0 |
| Dreamy Syn Tines | +9.5 | -2.1 |
| Calling Whl | +8.1 | -3.0 |

A bisect on `Dance Lead` (same images and inputs) puts the change at `86bfa004a`: the SHARC emulator zero-extended short-word loads although the firmware sets `MODE1.SSE`. So the DC and large word scale of [wavetable-window-scale](wavetable-window-scale.md) were an emulator fault. **VERIFIED** for `Dance Lead` (bisect); the same cause for the other nine is **ASSUMED**.

### 6.2 Ring taps

Gap = tap peak minus native held peak. Bounds as in section 1. **EMPIRICAL**.

| Tap | n | Median gap dB | SD dB | Corr | Host scale |
|---|---:|---:|---:|---:|---|
| PNO core 1 lane (organ) | 25 | 10.2 | 5.4 | 0.75 | yes |
| PNO core 2 voice window | 160 | 16.5 | 8.6 | 0.18 | no |
| SMP ring | 97 | 2.3 | 3.7 | 0.32 | no |
| SY ring | 101 | 7.5 | 7.2 | 0.02 | no |

### 6.3 Causes per program

The numbers are those of [chain-tap-census](chain-tap-census.md) s3; a program can have several. Every one of the 119 flagged programs has at least one. 14 programs have none (ranked by the organ tap, within 6 dB of its median).

| # | Cause | Programs | State |
|---|---|---:|---|
| 1 | PNO 2 window is the voice record | 160 | open: needs a live FX unit behind PNO core 2 |
| 2 | SY ring carries the stand-in sample | 101 | open in the chain harness |
| 3 | SMP ring is layer A before the chain | 97 | bus tap measured (section 5): spread in bounds, correlation not |
| 4 | Piano ranked by another engine's tap | 55 | the bus gives the piano its own level; no shared bus |
| 5 | Two piano layers | 34 | answered: no layer B difference ([piano-layer-b-bus](piano-layer-b-bus.md)) |
| 6 | Arp steps after the native hold | 31 | harness, opt-in: `--arp-wav-dir` with a longer hold. `5th Poly Arp` is no longer silent; 4 arp programs change their held peak by over 0.5 dB |
| 7 | Native very quiet (under -35 dBFS peak) | 16 | cause per program below |
| 8 | Organ lane far from the median | 8 | open (native or LLE) |
| 9 | Wavetable word scale at PNO 2 | 0 | gone: an emulator fault, fixed (6.1) |
| 10 | SY ring silent | 1 | `Unclocked Pad`: its voice comes with the first arp step ([sample-sy-slots](sample-sy-slots.md) s4b), inside the census hold, yet this harness stays silent; why is not determined |

**Cause 7.** The effects-off LLE host buffer of the full-sound census ([census-fwroute-2026-12-26.csv](data/census-fwroute-2026-12-26.csv)) is a host-scale reference. Its level gap per program, minus the median of the oracle setup, within 3 dB means the firmware is as quiet (**ASSUMED** limit).

| Verdict | Programs |
|---|---|
| Quiet on the firmware too (6) | Arctic Choir Whl, Heart Strings II, Choral Pad, Calm Before Whl, Vintage OB Pad, Strings and Saws |
| Native quieter than the firmware (10) | Glow Chords Whl (-33.6 dB), Danceflr Peak MW (-19.7), ZigZag Arp J3 (-17.7), ScissorSplit Whl (-15.5), Time Warp Saw (-13.0), J3 80 Underscore (-9.2), Replica Lead (-5.6), Vox DC5 (-4.1), Vox Im Down (-4.1), Vox Inna-Gadda (-4.1) |

No native change here; the ten are level faults for the synth and organ audits.

### 6.4 Reproduce

```bash
# inputs as in chain-tap-census.md (Reproduce); --native needs only entry, scene_1 and layers.synth_sample
python tools/program_rank_chain.py ... --smp SMP.bin --expect expect.jsonl --audio-for sample_entries.txt --workers 4
python tools/census_tap_causes.py --chain chain.jsonl --expect expect.jsonl --wav-dir wav --arp-wav-dir wav_arp \
    --previous docs/research/data/chain-tap-census.csv \
    --full-census docs/research/data/census-fwroute-2026-12-26.csv --csv docs/research/data/chain-tap-causes.csv
```

`wav_arp`: `ns4 render-patch ENTRY --frames 48000 --hold 30000` for the programs with an arpeggiator. `--previous` only compares the ring taps with the earlier census (and fills programs a partial run left out).
