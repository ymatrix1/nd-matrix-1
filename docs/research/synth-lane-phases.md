# Stage lane phases belong to the voice channel, and the four open items of the cutoff note

- **Checked:** 2026-12-26, OS v1.66 (table layout also read on v1.68), release build.
- **Sources (local, never committed):** the OS update files; the factory backup RevK v1.66 (programs only); `lle_engine_run` through `tools/lle_full_census.py` (`--probe`, `--wwatch` on PNO core 2), `sharc-disasm`; `lle_census_native`, `lle_layer_solo`. Data (derived numbers only): [data/synth-lane-phases.csv](data/synth-lane-phases.csv).
- **Question:** the follow-ups of [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md): 5th Poly Arp under `--synth-stage-unison`, Filter Bank Ld band pass, Ladder24 above 10 kHz, 80s Sci-Fi drive level.

## 1. Summary

| Item | Stage that differs | Action |
|---|---|---|
| 5th Poly Arp, 9 dB drop | Start phases of the single-oscillator stage lanes | **Ported** under `--synth-stage-unison` (section 2) |
| Filter Bank Ld band pass | None in the band pass. LFO start phase and polarity, and the fitted cutoff factors | No port: the existing switches close it (section 3) |
| 80s Sci-Fi drive level | None in the drive. The fitted MULTI gain | No port: `--synth-p verified` closes it (section 4) |
| Ladder24 above 10 kHz | Ladder position above the range native can express | **Open**, cause located (section 5) |

## 2. Lane phases

| Fact | Evidence |
|---|---|
| The stage frame of voice channel `c` holds the lane phases at `DM(0xC1F81 + 0x36 c)`, `[2 oscillator + lane]`. In the image channel 0 is all zeros and channel `c` is `c` times channel 1 (PNO and ORG core 2) | VERIFIED (image read, `lanes_from_sram` refuses any other shape; v1.66 and v1.68) |
| The stage does not run on a channel before its first note, then runs on every pass, also after the release | VERIFIED (run: `--wwatch pno2:0xC1F81:4`, no store before the key, 51,536 stores by tick 30,000 after a release at tick 2,000) |
| A later key on a used channel does not restart the phases: the key-on setup (`0x240D..`) was seen 16 times per store site over 40 notes, once per channel | VERIFIED (run, one program) |
| Notes go to channel 1, 2, ... while earlier channels are idle | VERIFIED (run, the phase mirror at `0xC2346 + 32 c`) |

So only the first note on channel 0 after a load starts coherent. Level of Unison 3 minus Unison 0, first 0.2 s, notes 1, 2, 3 (PURE saw, one C4 each; EMPIRICAL):

| Render | Note 1 | Note 2 | Note 3 |
|---|---:|---:|---:|
| LLE | +4.3 | -1.2 | -0.9 |
| Native default | -4.5 | -4.6 | -4.5 |
| `--synth-unison-sync` | +4.4 | +4.4 | +4.4 |
| `--synth-stage-unison`, this port | +4.4 | -3.1 | -4.4 |

`--synth-unison-sync` matches the first note only. [synth-unison-phase](synth-unison-phase.md) measured one first note per run.

5th Poly Arp, one C4 held 1.3 s, level relative to the same program at Unison 0 (dry):

| Unison | LLE | Before, `--synth-stage-unison` | Before, with `--synth-unison-sync` | Port |
|---:|---:|---:|---:|---:|
| 1 | +0.2 | -0.2 | +2.2 | -0.5 |
| 2 | +0.8 | -8.7 | +5.0 | +0.6 |
| 3 | +0.9 | -7.0 | +4.6 | 0.0 |

Port (`synth/lane_phases.rs`, `synth/p_start_phases.rs`, [D1610](../decisions/D1610-stage-unison-lanes-keep-channel-phases.md)): with `NS4_WAVE_TABLES` and `--synth-stage-unison`, voice slot `c` starts from the words of channel `c`, keeps its phases across notes and runs on while idle. ASSUMED: engine slot = firmware channel (the engine takes the first free slot, the firmware moves on to the next channel, so later notes differ in their exact beat phase); an idle channel runs at the increments of its last frame. Without the file nothing changes.

Not covered: the MULTI and SUPER tables (`0xC2336 + 32 c`) still restart on every note.

### 60 changed programs against the LLE

The 60 factory programs that change under the switch, wet, C4 twice. Gaps are native minus LLE; level is against the census offset of 10.7 dB. Median of the absolute gap; "better" and "worse" count moves over 0.5 dB (EMPIRICAL):

| Note | Measure | Before | Port | Better | Worse | Same |
|---|---|---:|---:|---:|---:|---:|
| 1 | level (dB) | 7.06 | 5.39 | 28 | 14 | 18 |
| 1 | colour (dB) | 7.42 | 7.38 | 19 | 11 | 30 |
| 1 | width (dB) | 6.19 | 3.40 | 30 | 14 | 16 |
| 2 | level (dB) | 5.73 | 6.44 | 20 | 13 | 27 |
| 2 | colour (dB) | 9.27 | 8.95 | 12 | 18 | 30 |
| 2 | width (dB) | 4.37 | 5.19 | 19 | 24 | 17 |

The first note improves. Later notes are mixed: their beat phase depends on the channel the note lands on, which the engine does not reproduce.

Four programs get more than 3 dB worse in level on note 1. Unison minus Unison 0, first note, three of them:

| Program | Layers | LLE at 0.0 / 0.2 s (dB) | Port (dB) | Reading |
|---|---:|---:|---:|---|
| Analog PWM | 1 | +5.2 / +4.1 | +5.3 / +4.5 | Unison matches; the level error is elsewhere |
| Sync Pulse Whl | 1 | +2.3 / +1.3 | +2.3 / +1.3 | Unison matches; the level error is elsewhere |
| 12dB Sweep | 3 | +3.1 / +0.9 | +4.1 / +3.1 | **Port limit:** every engine layer takes slot 0, so all start coherent |

Santoor Pluck (a sample layer and two others) was not broken down.

## 3. Filter Bank Ld

Three layers, saw, band pass, LFO triangle 0.1 Hz on cutoff. Each layer alone (`lle_layer_solo`), C4 velocity 100 held 1.3 s:

| Layer | LLE peak (Hz) | Default | `--synth-fw-cutoff` | plus `--synth-lfo-unipolar` | plus `--synth-fw-lfo-gen` | Colour gap: default, last (dB) |
|---|---:|---:|---:|---:|---:|---:|
| A | 1000 | 250 | 397 | 630 | 1000 | 25.8, 0.1 |
| B | 2520 | 794 | 1000 | 1587 | 2520 | 26.6, 0.7 |
| C | 8000 | 2520 | 2520 | 5040 | 8000 | 25.7, 3.3 |
| Whole program | 1000 | 250 | 397 | 630 | 1000 | 16.3, 4.2 |

The LLE corner starts at the top of the LFO swing and falls (`DM(0xC2925)`: knob 54.9 at tick 1,600, 49.0 at 60,000, velocity 1). The default LFO starts at the bottom. `--synth-fw-lfo-gen` (already ported) starts where the chip does.

## 4. 80s Sci-Fi

The program plays MULTI wave 1. Filtered minus filter off with `--synth-fw-cutoff --synth-filter-drive`:

| Drive setting | 0 | 1 | 2 | 3 |
|---|---:|---:|---:|---:|
| LLE (dB) | -4.4 | -4.4 | -3.1 | -1.6 |
| Native (dB) | -4.9 | -4.9 | -3.7 | -2.1 |
| Colour gap (dB) | 0.6 | 0.6 | 0.5 | 0.4 |

Without `--synth-filter-drive` the native filtered level is 6 dB under this (the ladder make-up of [synth-ladder-makeup](synth-ladder-makeup.md)). The default's colour gap of 6.6 dB, 13.9 dB above 10 kHz, goes with `--synth-fw-cutoff`.

The excess that is left is there with the filter off. Native minus LLE level with the filter off, the wave swapped, relative to PURE saw:

| Wave | Default | `--synth-p verified` |
|---|---:|---:|
| MULTI 0, 1, 2 | +7.3, +7.6, +7.6 | -0.2, +0.1, +0.1 |
| SUPER 0 | +2.4 | -1.1 |
| SUPER 1 | -1.2 | -1.2 |
| SHAPE saw | +5.2 | +5.2 |

## 5. Ladder24 above 10 kHz

The laser zap patch of [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md) section 4 (LP M, cutoff knob 59, resonance 93, envelope 98, G4). Strongest partial above 600 Hz (kHz):

| Time after onset (s) | 0.01 | 0.05 | 0.125 | 0.30 | 0.45 |
|---|---:|---:|---:|---:|---:|
| LLE | 13.0 | 13.0 | 14.6 | 7.2 | 3.1 |
| `--synth-fw-cutoff --synth-filter-drive`, 48 kHz | 10.2 | 10.2 | 10.2 | 6.4 | 3.1 |
| same, engine built at 86.8 kHz | 20.4 | 20.4 | 20.4 | 7.2 | 3.2 |

- `--synth-ladder-rate` and `--synth-knob-words` do not move the 48 kHz row.
- At the chip rate native follows the LLE from 0.3 s. The 48 kHz host is the whole gap there.
- Early in the sweep the chip's position word `DM(0xC2925)` reads **1.0111** (VERIFIED, run), the top of the strip ramp. Native clamps the position at 0.992 (`pole_hz_of_position`) and turns it into a pole frequency; up there row 2 of the coefficient table is positive, which a pole frequency cannot express.
- A port has to run the stage's own rows at the stage rate (about 2x the 48 kHz host) with positions up to 1.0111 and the chip's indexing past entry 127. It changes the CPU cost of every ladder voice and interacts with [D337](../decisions/D337-the-ladder24-law-is-host-rate-independent-by-default-at-the.md). Not done here.

## Implications

- `--synth-stage-unison` no longer needs `--synth-unison-sync` for the stage waves, and sync is wrong after the first note.
- Filter Bank Ld needs `--synth-fw-cutoff`, `--synth-fw-lfo-gen` and `--synth-lfo-unipolar` together; none of them is changed here.

## Follow-ups

- One channel allocator shared by the layers, so that layered programs take successive channels.
- Ladder stage at 2x rate, checked against `0x12549D` at positions above 0.99.
- `--synth-unison-sync` on notes after the first, for the PURE waves.
- MULTI and SUPER phase tables: check whether they run on between notes like the lanes.
