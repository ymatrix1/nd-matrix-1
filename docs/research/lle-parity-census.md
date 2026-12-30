# LLE parity census: which firmware lanes the native core matches, which it does not, and what is left to bring over

- **Checked:** 2026-12-27, latest run ([rerun](#rerun-of-2026-12-29)); sections 1 to 7: 2026-12-20 (`main` @ `03826a60f`, OS v1.66, release build `cargo +1.100.0`)
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (12 factory programs), v1.66 images in a golden directory (`C:/tmp/lledir6`: ARM `bank0_CODE.bin` / `bank0_SRAM.bin`, FX, ORG, PNO, SMP, SY, `boot_log.jsonl`, `sample.nsmp4`, `piano.npno`), `lle_golden` (`crates/nord-lle/src/golden/`), `ns4 render-patch`, `fx_parity_null`, `tools/lle_parity_census.py` (new, `tools/tests/test_lle_parity_census.py`), `tools/compare_core_lle.py`, `tools/make_program_eeprom.py`. Read: [golden-audio](golden-audio.md), [core-vs-lle-audio](core-vs-lle-audio.md), [lle-sy-layers-measured](lle-sy-layers-measured.md), [firmware-parity-audit](firmware-parity-audit.md), [emulator-vs-hardware-audio](emulator-vs-hardware-audio.md), [organ-level-per-engine](organ-level-per-engine.md), [chain-tap-census](chain-tap-census.md), [lle-fx-stage-install](lle-fx-stage-install.md), [lle-program-reverb](lle-program-reverb.md), [b3-leslie-native-vs-lle](b3-leslie-native-vs-lle.md), [arm-dsp-live-link-synth](arm-dsp-live-link-synth.md), [lle-engine spec](../specs/lle-engine.md). Data: [lle-parity-census.json](data/lle-parity-census.json) (numbers only, D20, D128). No firmware bytes, programs, samples or WAVs are committed.
- **Question:** engine lane by engine lane and FX slot by FX slot, does the LLE (the firmware's own ARM and SHARC images, `crates/nord-lle`) produce audio for a held key today, is it compared with the native core (`crates/nord-core`), by how many dB and in which bands do they differ, what is the first missing step where it is silent, and which firmware-verified laws is the native default still not using?

Tags follow `.agents/rules/provenance-in-code.md`: **VERIFIED** (reproduced by a command below), **EMPIRICAL** (one run of this harness), **ASSUMED**. No default is changed (D22).

**Update 2026-12-24:** the synth lane is compared in full sound (section 3.1). Sections 1 to 3, 5 and 6 otherwise describe the `lle_golden` run of 2026-12-20, where synth is silent.

## 1. Short answer

1. **Of 11 lanes run, 6 sound at the LLE host and 5 do not.** Sounding: organ B3, Farfisa, Pipe, sample layer A, piano (only with the SMP bus tap stand-in, ASSUMED), and organ Vox (only with the opt-in FX stand-ins; with the golden defaults its lane sounds and the host is digital silence). Silent: three synth programs (Smooth Lead, Dance Lead, Boxxx) and two SAMPLE programs whose sample sits on layer B or C (Glass Pad, Hangar Choir). FX Core 2 is silent in every run. EMPIRICAL (section 3).
2. **Only the organ lanes are compared with the native core with a usable level meaning.** Lane (before FX) native minus LLE, held RMS: Vox +0.7 dB, Pipe +0.7, Farfisa +5.2, B3 +6.8 (+2.6 with the stand-ins). The host gap is much larger (+17 to +24 dB with the golden defaults, +10 to +16 with the stand-ins) because the LLE host is the lane times a flat 0.151 and carries none of the program's FX. So the large organ level gap of the audit (+12 to +14 dB) is in the missing LLE stages, not in the native organ lane, which agrees with [organ-level-per-engine](organ-level-per-engine.md) (no `K` word in the firmware path).
3. **Spectrum is the real organ gap, not level.** LLE lane minus native, high band 2 to 8 kHz (default render): B3 -40.5 dB, Farfisa -27.2, Vox -11.2, Pipe -4.4; mean absolute shape error 14.1 (B3), 8.6 (Vox), 8.5 (Farfisa), 5.9 (Pipe) dB. For B3 and Farfisa the LLE lane has almost nothing above 2 kHz: percussion partials, key click and vibrato sidebands exist only in the native core ([core-vs-lle-audio](core-vs-lle-audio.md) s9: the lane adds no percussion partial).
4. **FX slots are validated against the firmware model, not through the LLE.** Default chain (`FirmwareFx::PARITY`) against the single-port firmware model nulls at -314 dB or better for Mod 1 (36 cases), Mod 2 (36), EQ (6) and delay (3); the **compressor is only -47.7 to -48.8 dB at amounts 64 and 127 (it was -85.6 to -89.7 dB on 2026-11-18)**, reverb is not ported by default (null -20.8 to +17.0 dB). The LLE host carries none of these stages (the ARM writes no stage record on its own). Section 4.
5. **Piano is audible in the LLE only with two stand-ins** (SMP bus tap and the D283 pace); the native render is 7.4 dB louder at the SMP lane and 10.8 dB at the host on Astoria Grand.
6. **New finding:** the compressor null regression (item 4), and the native-versus-LLE comparison for synth does not exist yet (section 5, the LLE synth lane is another session's task).

## 2. Method

| Item | Value |
|---|---|
| Programs (one per lane) | B3 Old Forest, Vintage Vox J3, Farfisa II, Cathedral Pipes (organ B3, Vox, Farfisa, Pipe), Astoria Grand (piano), Smooth Lead, Dance Lead, Boxxx (synth), Acoustic Guitar (sample A), Glass Pad (sample B), Hangar Choir (sample B and C) |
| LLE | `lle_golden --scenario pno-key` (organ, synth, 12,000 ticks), `smp-key` (piano, 6,000 ticks, `PianoBindAtArm`, SMP bus tap), `sy-key` (sample, 12,000 ticks, `BindAtArm` with the Accordion stand-in sample for every layer, PCM feed). The program is stored in the three scenario EEPROM files by `tools/make_program_eeprom.py`; note 60 velocity 100, on at 1/8 and off at 5/8 of the run (golden script), volume 127 (ASSUMED panel setting) |
| Config `plain` | golden defaults (the pin configuration) |
| Config `route` | opt-in stand-ins of the organ notes: `NS4_LLE_FIR_ACCEL=1 NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_FX_INSTALL=1000,25` ([lle-amp-stage](lle-amp-stage.md), [organ-level-per-engine](organ-level-per-engine.md)) |
| Native | `ns4 render-patch ENTRY --backup BK --note 60 --velocity 100 --frames 24000 --hold H`, H = the LLE note length (`native_hold_frames`: 12,000 frames for the 12,000-tick lanes, 6,000 for the 6,000-tick piano run, so the native note ends when the LLE note ends), as `def` (product defaults) and `all` (`--firmware-all --firmware-routing`) |
| Metrics | `compare_core_lle.compare`: held window 0.0875 s after the first sound for up to 0.25 s, mono, 5 bands, 19 third-octave shape bands after gain removal, onset by the 2 ms frame within 30 dB of the peak. "Native minus LLE" is the native render minus the LLE capture; a positive number means the native core is louder |
| Audible | the chip stream or host buffer peak is above 0 for a held key (`silent` / `driven` label of `lle_golden`) |

Limits: one note, one velocity, one program per lane, one run each (deterministic); the LLE sample lanes use one stand-in sample (Carina Accordion) for every layer so the SAMPLE level rows are not a parity claim; the piano row needs the bus tap; the 12,000-tick window is 0.5 s.

## 3. Lane census (measured)

Columns: stages that sound (peak above 0 at that chip), then the held-window RMS difference native minus LLE at the lane tap (pno1, smp or sy, before FX1) and at the host, for the default render and for `--firmware-all`. Full numbers: [lle-parity-census.json](data/lle-parity-census.json).

| Lane (program) | Config | Stages that sound | Lane, def / all (dB) | Host, def / all (dB) | Shape err (lane, dB) | LLE minus native high band 2 to 8 kHz (lane, dB) |
|---|---|---|---|---|---|---|
| organ B3 (Old Forest) | plain | pno1, fx1, host (host -36.4 dBFS) | +6.8 / +7.9 | +23.3 / +24.3 | 14.1 | -40.5 |
| organ B3 | route | same (host -23.8 dBFS) | +2.6 / +3.7 | +12.0 / +13.1 | 11.4 | -29.8 |
| organ Vox (Vintage Vox J3) | plain | **pno1 only; fx1 and host exact 0** | +0.7 / +12.9 | silent | 8.6 | -11.2 |
| organ Vox | route | pno1, fx1, host (host -33.0) | +1.5 / +13.6 | +16.1 / +28.2 | 4.6 | -3.4 |
| organ Farfisa (Farfisa II) | plain | pno1, fx1, host (-34.2) | +5.2 / +5.7 | +24.3 / +24.8 | 8.5 | -27.2 |
| organ Farfisa | route | same (-23.9) | +4.6 / +5.1 | +15.3 / +15.8 | 6.5 | -15.5 |
| organ Pipe (Cathedral Pipes) | plain | pno1, fx1, host (-34.1) | +0.7 / -1.6 | +17.1 / +14.8 | 5.9 | -4.4 |
| organ Pipe | route | same (-27.2) | +0.8 / -1.5 | +10.3 / +8.0 | 5.9 | -4.5 |
| piano (Astoria Grand) | plain, SMP bus tap | smp, fx1, host (-15.6) | +7.4 / +7.5 | +10.8 / +10.9 | 5.8 | -6.7 |
| synth (Smooth Lead) | plain | **none** (pno2 gets 19,423 posts incl. the key words) | not comparable (native peak -19.0 dBFS) | silent | | |
| synth (Dance Lead) | plain | none | native peak -21.4 dBFS | silent | | |
| synth (Boxxx) | plain | none | native peak -15.2 dBFS | silent | | |
| sample A (Acoustic Guitar) | plain | sy, fx1, host (-23.5) | -10.0 / -9.7 | +9.4 / +9.6 | 12.4 | +16.2 |
| sample B (Glass Pad) | plain | **none** (sy 337 posts) | native peak -27.1 dBFS | silent | | |
| sample B and C (Hangar Choir) | plain | none | native peak -30.9 dBFS | silent | | |

EMPIRICAL (one run each, deterministic). Readings:

- **Level at the lane is within 7 dB for every organ engine** (Vox and Pipe within 1 dB with the default render; `--firmware-all` is 13 dB louder on Vox and 2 dB quieter on Pipe, not explained here). The B3 default is already the D225 `B3Wheels` path with the firmware level law, and the route stand-ins move the LLE lane itself by 4.2 dB (+6.8 to +2.6) because the FIR accelerator restores the Leslie tail ([b3-leslie-fir-accel](b3-leslie-fir-accel.md)).
- **The host gap is the FX chain and the master**: host minus lane is +16.5 dB (B3), +19.1 (Farfisa), +16.4 (Pipe) and +3.4 (piano) with the defaults; it falls to +9.4 (B3), +10.7 (Farfisa) and +9.5 (Pipe) dB with the stand-ins, and is not a model comparison until the program's FX run in the LLE (item 2 of section 6).
- **Vox is the one organ lane whose host is silent under the golden defaults** while pno1 peaks at -24.2 dBFS: with the golden defaults the FX stage chain is not installed (item 2 of section 6), and the other organ lanes only reach the host through the flat master path; with the route stand-ins the Vox host sounds (-33.0 dBFS).
- **Sample A**: the LLE sample is a stand-in accordion for a guitar program, so the -10.0 dB lane / +9.4 dB host rows and the 16 dB high-band excess show a different sample, not a native error. Sample level parity needs the program's own sample (item 3).
- **Hangar Choir and Glass Pad** start the SY voice (337 messages) and stay silent, as [lle-sy-layers-measured](lle-sy-layers-measured.md) found: the SY writes frame words 2 to 5 and the golden bus never reads `NS4_LLE_SY_LAYERS`. With the flag in `lle_engine_run --sample` the host peaks stay near 0.003 to 0.005 (full scale 1.0) with one stand-in sample, far below the native peaks; that run was not repeated for this census.

### 3.1 Synth lane in full sound, native against LLE (bean ns4-y6wg)

- **Checked:** 2026-12-24 (`main` @ `63337fe2`, OS v1.66, Rust 1.101.0, release build, default `FirmwareOptions` with `NS4_WAVE_TABLES` set to the OS v1.66 update file).
- **Oracle:** `lle_engine_run --fx-routing firmware --master-clock` through `tools/lle_full_census.py`, the method and limits of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) sections 2 and 3. The `lle_golden` lanes of section 3 still give silence for the three synth programs: `lle_golden` has no firmware routing ([lle-fx-routing](lle-fx-routing.md) s10).
- **Set:** the 199 factory programs with a sounding synth layer: 194 compare, 3 are silent on both sides, 2 only in the LLE (`J3 Super Sawz`, `Silent Upright`). 115 of the 194 are synth only; the groups below use those. Per program: [lle-synth-gap-census.csv](data/lle-synth-gap-census.csv). Medians: [lle-parity-census.json](data/lle-parity-census.json) `synth_full_sound`.

Gaps are **native minus LLE** in dB, effects off (`dry`), note 60 at velocity 100. Level has the anchor 10.1 dB taken off: the median dry gap of the firmware-routing programs of the 384-program census of 2026-12-23. The LLE's absolute scale is unknown, so an error shared by every program is not visible (EMPIRICAL anchor, not a level claim against hardware). `colour` is the mean absolute third-octave gap. `low` (under 225 Hz), `mid` (to 2.25 kHz), `high` (to 9 kHz) and `air` (to 18 kHz) are signed means; a region with no counted band reads 0.0, which is why most medians of `low` and `air` are 0.0 at this note. `width` is side over mid: negative means the native render is narrower. All numbers are EMPIRICAL: one deterministic run.

The three programs of the bean:

| Program | Layers | Level | Colour | low | mid | high | air | Width | Level, colour with effects |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| Smooth Lead | 1 Analog, LP24 | +1.9 | 2.6 | 0.0 | -1.7 | +5.5 | 0.0 | 0.0 | +1.8, 3.4 |
| Dance Lead | 3 Analog, LP24, unison 3 | +2.5 | 16.9 | +20.6 | -9.1 | -21.9 | -15.7 | -24.0 | +3.6, 15.7 |
| Boxxx (piano muted natively) | Analog Ladder24, FM BandPass, Analog BandPass | +7.5 | 8.6 | 0.0 | -10.4 | -9.9 | +3.5 | 0.0 | +10.7, 9.6 |

By filter type (all sounding layers share it; `off` means the filter is switched off):

| Filter | Programs | Level | p25 to p75 | median absolute level | Colour | mid | high | Width | Representative (level, colour) |
|---|---:|---:|---|---:|---:|---:|---:|---:|---|
| LP12 | 36 | +1.4 | -2.9 to +4.9 | 4.2 | 5.9 | +1.8 | 0.0 | -12.7 | 5th Poly Arp (-0.3, 6.7) |
| LP24 | 26 | 0.0 | -4.6 to +2.7 | 4.2 | 6.5 | -1.8 | 0.0 | 0.0 | Synth Engine (-0.7, 4.8) |
| Ladder24 | 18 | -2.1 | -6.3 to +1.4 | 3.1 | 4.5 | +0.6 | 0.0 | 0.0 | Trumpet Synth (-2.6, 1.6) |
| BandPass | 3 | +4.5 | +1.5 to +5.5 | 4.5 | 5.5 | +2.0 | +2.5 | 0.0 | Widthh (+4.5, 5.5) |
| HighPass | 3 | -3.7 | -4.7 to -2.5 | 3.7 | 2.2 | +0.5 | 0.0 | 0.0 | Replica Lead (-5.6, 4.2) |
| mixed | 28 | +1.3 | -2.6 to +4.3 | 3.8 | 7.5 | +0.6 | 0.0 | -13.7 | HP Splash Whl (+2.9, 7.8) |
| off | 1 | +6.5 | | 6.5 | 37.5 | +7.2 | -23.9 | 0.0 | Synth Clarinet |

By oscillator family:

| Oscillator | Programs | Level | p25 to p75 | median absolute level | Colour | low | mid | high | Width | Representative (level, colour) |
|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---|
| Analog | 98 | -0.6 | -4.1 to +2.8 | 3.9 | 5.5 | 0.0 | +0.5 | 0.0 | 0.0 | Synth Engine (-0.7, 4.8) |
| FM | 5 | +4.5 | +4.5 to +6.5 | 4.5 | 17.5 | +0.1 | +10.8 | +5.3 | -19.8 | Synth Clarinet (+6.5, 37.5) |
| Wavetable | 2 | -1.4 | -1.5 to -1.2 | 1.4 | 6.3 | +2.3 | +3.6 | -7.6 | 0.0 | Dreamy Syn Tines (-1.7, 4.7) |
| mixed | 10 | +4.5 | +3.4 to +5.4 | 4.5 | 6.9 | 0.0 | -0.1 | +1.5 | -12.2 | Gravity Whl (+4.3, 7.3) |

The Sample oscillator mode is counted as a sample layer by the census and is not in these groups.

Readings:

- **The level medians are small and the spread is large.** Over the 115: median +0.5 dB, median absolute gap 4.1 dB, 67 over 3 dB. The largest are Dramatic Opening (-44.4), Glow Chords Whl (-33.6), Danceflr Peak MW and Short Chords (-19.7) and ZigZag Arp J3 (-17.7).
- **Colour is over the 4 dB limit in 79 of 115.** Median 6.1 dB. Largest: Synth Clarinet (37.5, FM, filter off), Scream Lead AT (27.4), Burning Lead (25.8), Dramatic Opening (24.0).
- **Width follows unison.** 54 programs are more than 10 dB apart in width, 48 of them with unison. Median width gap with unison -13.9 dB, without 0.0.
- **The filter groups do not single out one type.** LP12, LP24 and Ladder24 have overlapping level ranges and colour medians of 4.5 to 6.5 dB. BandPass, HighPass, FM and Wavetable have 2 to 5 programs each, too few for a ranking. The groups are not controlled for the other settings, so they do not attribute a gap to the filter or oscillator.
- This does not say which side is wrong. No hardware comparison was made.

Reproduce (the image directory `DIR` is built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `synth.txt` holds the entry names whose `engines` contain `synth` in an `index.jsonl` over the whole bank). `--jobs 1` for the native step: 4 jobs ran out of memory on a 15 GB machine.

```bash
export NS4_WAVE_TABLES=OS-UPDATE-FILE
target/release/lle_census_native BK.ns4b W --event 1500:on:60:100 --event 9500:off:60 --ticks 14000 --jobs 1 --only-file synth.txt
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --jobs 4
uv run python tools/lle_census_metrics.py measure --work W --out W.csv
uv run python tools/lle_synth_gap_census.py --work W --census W.csv --out docs/research/data/lle-synth-gap-census.csv --json docs/research/data/lle-parity-census.json --checked 2026-12-24 --base 'main @ 63337fe2'
```

## 4. FX slots, master and Leslie

LLE through the engine means the stage runs inside the booted firmware. "Native vs firmware model" is `fx_parity_null` on 65,536 frames of noise: the default chain (`FirmwareFx::DEFAULT` = `PARITY`, every port on except reverb) against the single-port model that is checked word for word against the SHARC oracle, null depth in dB (more negative is better; -300 is bit-exact). Run 2026-12-20, [lle-parity-census.json](data/lle-parity-census.json) `fx_null`.

| Slot | LLE through the engine | Default chain vs firmware model | Where the firmware parity was shown | Tag |
|---|---|---|---|---|
| Amp (type 1 to 11, drive 0 to 127) | **Yes, installed by the pump** (`0x124AF2` x3 and `0x124CD0` x2); transparent (median -0.2 dB, [lle-amp-stage](lle-amp-stage.md) 6) | 27 cases: -336 to -323 dB for drive 0 and 5; drive 10 reads 0.0 (the port is silent there, D158, OQ38) | oracle D158 | EMPIRICAL (run), the drive 10 rows are the known port gap |
| Mod 1 (A-PAN, TREM, RM, A-WAH, WAH, PUMP) | No (no stage record) | 36 cases -325.5 to -316.3 dB | laws exact at 44 values ([fx-mod1-validation](fx-mod1-validation.md)); oracle null -72 dB or better | VERIFIED |
| Mod 2 (PHAS, FLANG, CHOR, VIBE, ENS, SPIN) | No | 36 cases -327.5 to -320.2 dB | oracle null -72 dB or better; ENS and SPIN against the FX chip -77.7 / -95.0 dB ([fx-mod2-validation](fx-mod2-validation.md)) | VERIFIED |
| Delay (laws, time, tempo) | No | 3 cases -326.9 to -324.4 dB | time law and tempo sync VERIFIED (D64, [fx-delay-tempo](fx-delay-tempo.md)) | VERIFIED |
| Compressor | No | 4 cases: -326.0 (amount 32) but **-48.8, -47.7 and -48.8 dB** (amounts 64, 127, 64 fast); `program-ranking-fx` s3.3 had -89.7 to -85.6 dB on 2026-11-18 | image row against the oracle chain -102 to -108 dB ([fx-compressor-row](fx-compressor-row.md)) | EMPIRICAL (regression since the note, cause unknown, bean ns4-aj6l) |
| Tone stack / EQ | No | 6 cases -334.2 to -314.5 dB | `fw_tone_stack` oracle golden ([fx-eq-words](fx-eq-words.md)) | VERIFIED |
| Reverb (12 types) | **Default off (tail silent):** without `NS4_LLE_BOOT_POOLS=1` / `--fx-reverb`, tail is `-194.6 dB` (`lle_golden`) / `-258.3 dB` (`lle_engine_run`). **Opt-in reverb stage:** `NS4_LLE_BOOT_POOLS=1` (D349, PR #987, serves line lengths `+0x34`, `+0x38`) with `NS4_LLE_FX_INSTALL=2600,50` and `NS4_LLE_FX_EDIT=1BA=3` gives FX Core 1 a tail (`-49.8 dB` wide stereo), as does `lle_engine_run --fx-reverb 3` (`-46.6` / `-58.6 dB`). The pools alone install no reverb stage ([commands](core-vs-lle-audio.md)). `fx2` stays silent (`0.000000`) in every run | **Not ported by default** in 2026-12-20 run: 24 cases, null -20.8 dB at amount 32 and +4.9 to +17.0 dB at 127 (native default later flipped by D410) | firmware-reverb (VERIFIED words, D410) | EMPIRICAL |
| Leslie (B3 rotary) | Yes with the pump and FIR accelerator ([b3-leslie-fir-accel](b3-leslie-fir-accel.md)) | the default engine rotary is dark against the LLE chain (presence share -45.3 against -2.8 dB, brilliance -75.4 against -20.1); `--leslie firmware --leslie-ring firmware` matches it (-2.4 / -17.2 dB) | the hardware clip prefers `advance` (score 5.6 against 8.91 for ring `firmware`), OQ42 | VERIFIED (run), hardware gap open |
| Master / DAC | **Yes**: FX1 master 0.1866 times the mixer, DAC word `fix(clip(2 x))`; host = lane x 0.151 when no stage acts | none: the native core has no master stage and clamps at 1.0 (86 programs reach full scale on an 11-note chord) | [lle-amp-stage](lle-amp-stage.md) addenda 6 to 12; ns4-f9dk | VERIFIED (words), the native gap is a missing stage |
| FX Core 2 | **No**: silent in every run, gets no program data from the ARM | n/a | PR 894, [lle-fx-stage-install](lle-fx-stage-install.md) | EMPIRICAL |

## 5. First missing step per silent or uncompared lane

| Lane | First missing step (existing probe tools) | Owner / status |
|---|---|---|
| **Synth** (3 of 3 silent) | The key words reach PNO core 2 (`DM 0xC1DCC/0xC1DCD`: 0x0B00E221/0x0B00E280 at pass 1,357, 0x0800E2xx at the release, pass 6,782 in `wav_plain/pno-key_12000_pno2_posts.txt`), and pno2 gets 19,423 posts; its stream and the host stay exactly 0. The standalone live link of the same program reaches a voice window peak of 0.45 on PNO core 2 ([arm-dsp-live-link-synth](arm-dsp-live-link-synth.md)), and "the synth voice ends in the channel record, not in a lane": the engine taps `Lane{set 2, pair 0}` of the tone chips ([lle-engine-run](lle-engine-run.md) finding 2). The step between the voice's channel record (`0xC1F89`) and the lane the tap reads is not in the engine. A `lle_engine_run` run with the key held (2,500 ticks) shows pno2 in/out 0.0 and no non-finite words | the session on the LLE synth lane (id local_a6d36df4); not touched here. Bean ns4-y6wg re-runs this census when it lands |
| **Sample layers B and C** | Golden bus never routes SY words 2 to 5 to FX1 (`enable_sy_layer_routes` is called only by `LleEngine::new` and `lle_sharc_bus`); the ARM voice start itself works (337 SY messages) | bean ns4-jejc (a small opt-in in `golden/fw.rs`, with a test that fails first) |
| **Sample own samples** | The ARM has no storage model: `sample_bind.rs` hooks the loader and writes the library directory by hand; one stand-in file serves every layer; the SY unpacker consumes the chain stream correctly once aligned ([golden-audio](golden-audio.md) s20) | the FFS mount path of s21 to s23, bean ns4-jejc |
| **Vox host silent (plain)** | The FX stage chain stays on the null stubs because the ARM never installs the 35 stages (`0xC021EEA0` pump never entered, writers `0xC021D928` / `0xC021DA80` / `0xC021DC14` never run) | bean ns4-xic0 |
| **Piano** | The ARM's post-recall settle job writes 0.0 to the four SMP gate words `0x9403E`, `0x94042`, `0x94046`, `0x9404A` at ticks 419 to 443; what re-opens them is unknown (the type 12 event of `0xC00A5270` is never delivered, the select `0xC00AAA58` is only called by the harness bind) | bean ns4-d83b, OQ49 |
| **FX slots (Mod 1, Mod 2, delay, compressor, EQ)** | Not installed through the engine; native parity is shown against the firmware model and the oracle only | bean ns4-xic0 |
| **Reverb** | **Fixed behind opt-in (D349, PR #987):** `NS4_LLE_BOOT_POOLS=1` serves boot-time line lengths `+0x34`, `+0x38` (`0xC011738C` / `0xC0117770`). With a reverb stage installed, FX Core 1 has a tail in `lle_golden` (`-49.8 dB` with `FX_INSTALL=2600,50` and `FX_EDIT=1BA=3`) and `lle_engine_run --fx-reverb 3` (`-58.6 dB`). Without the opt-in the tail stays silent (`-194.6 dB` / `-258.3 dB`); `fx2` stays exact `0` in every run. No default flip (D22) | bean ns4-vb5h, D349 |
| **Arpeggiator, morph, velocity laws** | ARM-side, outside the audio chain: verified by ARM replays (D159, D166, D168), not part of an LLE audio comparison | no gap |

## 6. Ranked plan (by audible impact)

Impact = programs reached times the dB or spectral gap, using the 384-program sweep of [firmware-parity-audit](firmware-parity-audit.md) and the six hardware clips of [emulator-vs-hardware-audio](emulator-vs-hardware-audio.md) (default scores: B3 7.40, Vox 2.89, Pipe 2.19, Velvet piano 2.02, Smooth Lead 0.64, A:25 4.92; no firmware flag moves a synth clip by more than +0.4 in the good direction). Epic [ns4-tg1t](../../.beans/ns4-tg1t--lle-parity-census-bring-the-firmware-lanes-into-th.md). The parity audit items it already carries (host rate ns4-7l7r, organ level ns4-b1e0, piano level ns4-gf6r, synth P rows ns4-85lr, FX defaults ns4-3o4j, dead flags ns4-juei, master stage ns4-f9dk, taps ns4-7d2q) are not repeated.

| # | Item | Reach | Gap (this census) | Bean |
|---|---|---|---|---|
| 1 | Synth lane end to end: native versus LLE once the LLE synth lane sounds | 263 of 384 programs have a synth layer | no comparison today; native synth flags (filter gain 78, oracle P 67, ADR 21, FM 16, stage3 10 programs) validated in isolation only | ns4-y6wg (blocked on the LLE synth session) |
| 2 | LLE FX stage install: the ARM event that starts the pump | every program; the host of every lane | host gap +10 to +24 dB for organs, Vox host silent, FX slots not testable | ns4-xic0 |
| 3 | Sample layers B and C and the program's own sample | 113 SAMPLE programs, 59 with a B or C sample | 2 of 3 sample lanes silent; the A row is a stand-in | ns4-jejc |
| 4 | Organ lanes: percussion step, B3 high band, Farfisa level law | 44 organ programs | B3 high band -40.5 dB, percussion +12 dB native only, Farfisa +5.2 dB at the lane | ns4-7hud |
| 5 | Piano lane without the SMP bus tap | 155 piano programs | lane +7.4 dB, host +10.8 dB, 6.7 dB high band | ns4-d83b |
| 6 | Reverb line lengths and the native reverb against the firmware reverb | 348 programs (flag reach), 12 types | null +17 dB at amount 127 (2026-12-20); **LLE FX Core 1 tail restored opt-in** (D349, PR #987, measured 2026-12-28: `-49.8 dB` with `NS4_LLE_BOOT_POOLS=1`, `FX_INSTALL=2600,50` and `FX_EDIT=1BA=3`; `lle_engine_run --fx-reverb 3`: `-58.6 dB`); defaults still silent (`-194.6 dB` / `-258.3 dB`) and `fx2` silent | ns4-vb5h (completed) |
| 7 | Compressor default null regression | programs with the compressor on | -88 dB to -48 dB depth | ns4-aj6l |

Existing beans that the census confirms and re-ranks, no new bean: **ns4-b1e0** (organ level: the LLE says no `K`, the lane is within 7 dB, the term sits between the lane and the clip, FX Core 2 first), **ns4-f9dk** (master stage: the LLE has the DAC word and 0.1866, the native core has nothing), **ns4-7l7r** (host rate: PR 953 landed, re-run the rate sweep).

### 6.1 Firmware-verified laws that are still opt-in or unused by the native default

From the parity audit table plus this census. "Verified" means the law matches the firmware or the LLE; none is a default because D22 asks for a hardware clip that does not get worse (D136).

| Law | Flag | Programs moved | Verified against | Why it is still opt-in |
|---|---|---|---|---|
| Piano SMP slew and chain level path | `--piano-slew-fw`, `--firmware-piano-chain` | 140 / 152 | SMP words, LLE chain | 8 to 16 dB under the clips (D331, OQ20) |
| Organ chain level (no `K`) | `--organ-level chain` | 23 organ programs | LLE lane: Vox +0.6 dB, B3 -3.5 dB | B3 clip -13.4 dB (OQ24); the term between lane and clip is unknown |
| Firmware Leslie | `--leslie firmware` (ring `firmware`) | 12 | LLE chain, presence within 0.4 dB | the clip prefers ring `advance`; OQ42 |
| Firmware reverb | `--firmware-reverb`, `--firmware-fx-ports reverb-mix` | 348 / 345 | words VERIFIED | Native default since D410; LLE tail restored only with the opt-in reverb stage (D349, item 6); it stays off by default (D22) |
| FX defaults table | `--fx-defaults-firmware` | 55 | ARM table (D101) | Vox clip +1.13 worse, OQ34 |
| Synth filter type 3 | `--synth-stage3` | 10 | SHARC (D177) | no clip |
| B3 percussion gain step | `--b3-percussion-gain on` | 5 | LLE shared word, -2.0 dB | native percussion level ASSUMED (item 4) |
| ADR law | `--synth-fw-adr-law` | 21 (258 move) | ARM | no clip separates it |
| Sample pitch | `--sample-pitch fw` | 62 (median 0.09 dB) | ARM zone words | root and rate checked against them on 2026-12-24 ([sample-pitch-census](sample-pitch-census.md)) |
| Piano key-up, timbre, bus | `--piano-keyup-fw`, `--firmware-piano-timbre`, `--firmware-piano-bus` | 130 / 78 / 150 | partial | below the 3 dB criterion |

Default already at firmware parity (nothing left): FX ports for Mod 1, Mod 2, EQ, delay and amp, compressor ordering (D214, see item 7), synth and piano layer level `(v/127)^2`, arpeggiator, morph, velocity laws.

## Implications

- The native organ **lanes** already sit within 7 dB of the firmware lane; the audit's +12 to +14 dB organ level gap is the part of the signal path that the LLE does not run (FX stages, master) plus the missing clip term, not a native lane error. Do not touch the organ level default on this evidence (D22).
- The largest unmeasured native surface is **synth** (263 programs): the LLE cannot say anything about it yet, so every synth flag of the audit is validated against 16 clips and ORG rows only.
- The cheapest wins for the census itself are in the harness: sample layers B and C in the golden bus (ns4-jejc) and the FX install event (ns4-xic0), both of which turn rows from "silent" to "compared".
- The FX slots are in good shape by the null test (Mod 1, Mod 2, EQ, delay at -314 dB or better); compressor depth and reverb are the two that are not.

## Follow-ups

1. Ranked beans under the epic (section 6).
2. Re-run `tools/lle_parity_census.py` after each LLE merge and after the synth lane lands; the table in the JSON keeps one row per lane and config.
3. Owner decisions that need hardware evidence (OQ20, OQ24, OQ34, OQ42) are listed in section 6.1; this census changes none of them.
4. Synth, after section 3.1: unison width, then the programs with the largest level and colour gaps (Dramatic Opening, Glow Chords Whl, Dance Lead, Synth Clarinet).
5. New unknowns: [OQ68](../OPEN-QUESTIONS.md) (FX install trigger), OQ69 (compressor null depth), OQ70 (synth lane between voice record and tap).

## Reproduce

```powershell
$env:CARGO_TARGET_DIR='C:\tmp\target-census'
cargo +1.100.0 build --release -p nord-tools --bin lle_golden --bin fx_parity_null -p nord-core --bin ns4
$t = "$env:CARGO_TARGET_DIR\release"
$bk = '.reference\Nord Stage 4 Factory Restore RevK v1.66.ns4b'
# images: a golden directory (FX ORG PNO SMP SY arm boot_log.jsonl, arm/sample.nsmp4, arm/piano.npno)
uv run python tools/lle_parity_census.py run --work C:\tmp\census --images C:\tmp\lledir6 --backup $bk --bin $t --route
& "$t\fx_parity_null.exe" > C:\tmp\census\fxnull.csv
uv run python tools/lle_parity_census.py collect --work C:\tmp\census --out docs\research\data\lle-parity-census.json --fx-csv C:\tmp\census\fxnull.csv --checked 2026-12-20 --base 'main @ 03826a60f'
```

`run` takes about 1 minute per lane and config at 12,000 ticks. The synth probe of section 5 is `lle_engine_run --dir DIR --ticks 2500 --runs 1 --note-on 312:60:100 --boot-log DIR/boot_log.jsonl --volume 127` with `DIR/arm/eeprom.bin` holding the program.

## Rerun of 2026-12-26 on the firmware routing

`main` @ `be066b4c`, OS v1.66, note 60, velocity 100, one run per lane and config. Data: [lle-parity-census-fw.json](data/lle-parity-census-fw.json). The sections above and `lle-parity-census.json` are the 2026-12-20 golden-default run. All numbers **EMPIRICAL**; the LLE host scale is unknown, so a level gap is not a level claim.

`plain` now sets `FW_ENV` (`tools/lle_parity_lanes.py`): `NS4_LLE_FW_ROUTING`, `NS4_LLE_BOOT_POOLS`, `NS4_LLE_FX_FW_RATE`, `NS4_LLE_FX_FIR`, `NS4_LLE_FIR_ACCEL`, `NS4_LLE_MASTER_CLOCK`, all `1`. `--golden-routing` runs `plain` without them. `route` keeps only its stand-ins.

| Lane | Host audible | Last stage that sounds | LLE host peak dBFS: plain / route | Lane, native minus LLE held RMS dB: plain / route | Host, native minus LLE dB: plain / route |
|---|---|---|---:|---:|---:|
| organ B3 | yes | host | -29.1 / -23.8 | -4.4 / -4.5 | 10.1 / 5.0 |
| organ Vox | yes | host | -33.5 / -33.0 | -4.9 / -5.4 | 9.6 / 9.2 |
| organ Farfisa | yes | host | -27.9 / -23.9 | 5.2 / 5.2 | 19.8 / 16.0 |
| organ Pipe | yes | host | -32.3 / -27.2 | -8.9 / -9.0 | 5.7 / 0.5 |
| synth Smooth Lead | yes | host | -32.9 | - | 11.4 |
| synth Dance Lead | yes | host | -29.9 | - | 7.8 |
| synth Boxxx | yes | host | -21.5 | - | 1.4 |
| piano | no | `smp` chip | - | 0.2 (`smp`) | - |
| sample A | no | `sy` chip | - | -9.9 (`sy`, stand-in sample) | - |
| sample B, sample B+C | no | none | - | - | - |

- **The lanes of `plain` and `route` agree within 0.5 dB** on all four organ engines. The host still differs by up to 5.2 dB (route replaces the wiring with its assumed core alias and strip transmit).
- **The served stage pools close the B3 lane gap.** Without `NS4_LLE_BOOT_POOLS=1`, B3 `plain` reads -0.3 dB on the lane against -4.5 dB for `route`. Removing one stand-in at a time from `route`, only `NS4_LLE_FX_INSTALL` moves the lane (B3, 4.2 dB). The ARM makes the same install itself once the pools are served ([lle-fx-pump-start](lle-fx-pump-start.md)).
- Organ Vox sounds at the host without `NS4_LLE_FX_INSTALL`. The harness default (`lle_golden` with no variable) is unchanged and still silent there.
- **First missing step, piano and sample A:** the chip sounds, and `lle_golden` has no route from its output to the FX chain under this routing. `lle_engine_run` carries both ([census-families-2026-12-26](census-families-2026-12-26.md)).
- **First missing step, sample B and B+C:** no chip sounds. The SY frame words of layers B and C are not read by the golden bus ([lle-sy-layers-measured](lle-sy-layers-measured.md), bean `ns4-jejc`).
- The three synth lanes sound at the host. Boxxx needs `NS4_LLE_MASTER_CLOCK=1` (arpeggiator).
- `fx_parity_null` on the same build: Mod 1, Mod 2, EQ and compressor parity are at -314 dB or deeper. The delay parity null read -3.8 to -7.8 dB (-324 to -327 dB on 2026-12-20) because the model case lacked the delay filter that became default in `769f3c05` (D1152, found by bisect); with the case fixed (`ns4-dlyn`, `fx_cases.rs`) it is -322.4 to -325.9 dB. `fx_null` in the JSON holds the fixed numbers.
- Per filter type and oscillator family, with third-octave colour: [census-families-2026-12-26](census-families-2026-12-26.md) sections 4 and 5.

```bash
uv run python tools/lle_parity_census.py run --work W --images DIR --backup BK.ns4b --bin target/release --route
target/release/fx_parity_null > W/fxnull.csv
uv run python tools/lle_parity_census.py collect --work W --out docs/research/data/lle-parity-census-fw.json --fx-csv W/fxnull.csv --checked 2026-12-26 --base 'main @ be066b4c'
```

## Rerun of 2026-12-27

`main` @ `df9a4ac2`, OS v1.66, note 60, velocity 100, the same lanes, configs and switches as the 2026-12-26 run. Data: [lle-parity-census.json](data/lle-parity-census.json) now holds this run (its `synth_full_sound` block is unchanged; the 2026-12-20 lane table of the sections above is in git history at `03826a60f`). All numbers **EMPIRICAL**.

| Lane | Host audible | Last stage that sounds | Lane, native minus LLE held RMS dB: plain / route | Host, native minus LLE dB: plain / route |
|---|---|---|---:|---:|
| organ B3 | yes | host | -4.1 / -4.1 | 10.5 / 5.3 |
| organ Vox | yes | host | -3.2 / -3.6 | 11.4 / 11.0 |
| organ Farfisa | yes | host | 4.7 / 4.7 | 19.3 / 15.4 |
| organ Pipe | yes | host | -6.0 / -6.1 | 8.6 / 3.4 |
| piano | no | `smp` | 0.0 | - |
| synth Smooth Lead | yes | host | - | 11.9 |
| synth Dance Lead | yes | host | - | 10.8 |
| synth Boxxx | yes | host | - | 1.2 |
| sample A | no | `sy` | -9.7 | - |
| sample B | no | none | - | - |
| sample B+C | no | none | - | - |

- The verdicts are those of 2026-12-26: 7 of 11 lanes sound at the host; piano and sample A stop at their chip, sample B and B+C sound nowhere. The first missing steps are unchanged.
- Gaps that moved by 1 dB or more are native-side (the LLE host peaks are equal): organ Pipe lane -8.9 to -6.0, Vox lane -4.9 to -3.2, synth Dance Lead host 7.8 to 10.8. The commits were not traced.
- `fx_parity_null` gives the same summary as on 2026-12-26 for six of the seven families. Amp changed: worst parity null -0.0 to -0.6 dB (now `mode8-drive0`, was `mode8-drive10`) and engine null up to 30.4 dB (was 34.8). Not traced.

```bash
uv run python tools/lle_parity_census.py run --work W --images DIR --backup BK.ns4b --bin target/release --route
target/release/fx_parity_null > W/fxnull.csv
uv run python tools/lle_parity_census.py collect --work W --out W/lanes.json --fx-csv W/fxnull.csv --checked 2026-12-27 --base 'main @ df9a4ac2'
# then copy checked, base, note, lanes and fx_null into docs/research/data/lle-parity-census.json
```

## Rerun of 2026-12-29

`main` @ `abb9d22e` plus `lle_golden --synth-cores`, which the harness now passes to the `plain` runs other than `smp-key` ([lle-census-synth-cores](lle-census-synth-cores.md)). Data: [lle-parity-census.json](data/lle-parity-census.json) holds this run. The tables above are unchanged history. All numbers **EMPIRICAL**.

| Lane | Host audible, before | Host audible, now | Host, native minus LLE dB (default render) |
|---|---|---|---:|
| sample A | no | yes | 5.6 |
| sample B | no | yes | 7.3 |
| sample B+C | no | yes | -6.0 |
| synth Dance Lead | yes | yes | 10.8 to 10.4 |

- 10 of 11 lanes sound at the host. Piano still stops at `smp`.
- The eight organ rows, Smooth Lead and Boxxx are the same before and after.
- The sample rows use one stand-in sample for every layer, so they are not a level parity claim. Per-program sample levels are in [sample-layers-bc-lle-vs-core](sample-layers-bc-lle-vs-core.md) s8.

## Synth rerun of 2026-12-29

[census-synth-2026-12-29](census-synth-2026-12-29.md): the synth-only programs in full sound. Over the 115 of 116 that compare in both runs: median score 1.52 (2.16 on 2026-12-26), 29 at 1 or under (10). The largest cause left is the default cutoff path.
