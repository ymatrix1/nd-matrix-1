# Synth firmware cutoff: why it helps against the LLE and hurts on the hardware clips

- **Checked:** 2026-12-26, `main` at `9c81d5ae9`, OS v1.66, release build.
- **Sources (local, never committed):** the OS v1.66 update file, the factory backup RevK v1.66 (programs only), `lle_engine_run` (real ARM and SHARC images, program recalled from the EEPROM, set up as `tools/lle_full_census.py` does), `lle_census_native`, `ns4 render-patch`. The hardware clips and the video were **not** available: no number here is a new comparison with hardware. Data (derived numbers only): [data/synth-fw-cutoff-clips-lle.csv](data/synth-fw-cutoff-clips-lle.csv).
- **Question:** `--synth-fw-cutoff` helps against the LLE ([video-presets PR 1558](https://github.com/ymatrix1/nd-matrix-1/pull/1558)) and hurts the 17-clip guard ([synth-fw-cutoff](synth-fw-cutoff.md) s4). Which stage of the port is wrong? Why do four factory programs get worse with the switches?

Gaps are native minus LLE. Level is relative to the census median dry gap of 10.7 dB; colour is the spectrum shape gap of `tools/lle_census_audio.py`. Switch names: `cut` = `--synth-fw-cutoff`; `five` = `--synth-fw-fm --synth-unison-sync --synth-filter-drive --synth-lfo-unipolar --synth-stage3`; `six` = `five` + `cut`. Every number is **EMPIRICAL** (one deterministic run). Native renders ran with `NS4_WAVE_TABLES` set unless said.

## 1. Short answer

1. **No fault was found in the cutoff port.** With the switch, over the clip programs, keys, velocities and video-confirmed passages native is mostly closer to the LLE (section 2; the losses are at most 1.7 dB). No port change follows.
2. **The clip result is not evidence against the port.** The default's fitted factors were chosen on some of those clips, and the replay velocity (100) is a guess that moves Silk Pad's brightness by more than the whole disagreement.
3. **The four programs that "get worse" are not caused by the cutoff switch** (section 5).
4. **One clip stays unexplained:** the laser zap. There the LLE itself is brighter than the recording (section 4).

## 2. Stage by stage

| Stage | Check | Result |
|---|---|---|
| Parameter words | `--probe` after recall, Silk Pad: common words cutoff, resonance, Osc Ctrl, filter envelope amount and the strip rate words | The program's knobs arrive (cutoff knob 53, resonance 13, envelope amount 44 / 127). The recall gap noted on 2026-12-23 ([synth-fw-cutoff](synth-fw-cutoff.md) s3) no longer applies to this setup |
| Cutoff law and envelope amount | colour gap over 11 clip programs, note 60 velocity 100 and keys 40 / 76 at velocity 40 / 127 (55 runs per variant) | median `def` 5.0, `cut` 3.4, `five` 3.7, `six` 2.5 dB; `cut` against `def` 29 better, 9 worse, 17 within 0.3 dB |
| Envelope velocity | Silk Pad, same grid | `def` 1.4 to 13.4 dB, `cut` 0.9 to 3.2 dB at every velocity |
| Key tracking | keys 40, 60, 76 | worst loss with `cut` on any clip program 1.7 dB (80s Sci-Fi, key 76, velocity 127), then 0.8 dB |
| Resonance | 0.10 to 0.84 over these programs | covered by the rows above; Filter Bank Ld (band pass) stays 8.5 to 14.5 dB with `six` and 7.4 to 16.6 without the cutoff switch |
| Drive | 80s Sci-Fi (Ladder24, drive 1) | `--synth-filter-drive` raises the level 6 dB with the OS file (the Ladder24 makeup gain, [synth-ladder-makeup](synth-ladder-makeup.md)) and 1 dB without it. Colour does not move. Not a cutoff term; open |

Video-confirmed notes, first 8 s of each window, colour in dB:

| Passage | `def` | `cut` | `five` | `six` |
|---|---:|---:|---:|---:|
| Horizon Whl | 4.5 | 4.1 | 4.5 | 4.1 |
| Leaky Stabs II | 4.0 | 4.0 | 3.0 | 3.0 |
| 80s Sci-Fi | 2.9 | 3.3 | 2.8 | 3.0 |
| 12dB Sweep | 7.7 | 5.5 | 7.7 | 5.5 |

## 3. Why the clips prefer the default

**Fitted on the clips.** [synth-validation](synth-validation.md) s9 chose these `p_table.rs` factors by grid on the clip score: SUPER wave 0 cutoff 0.45 on `pad_silk`, SUPER 1 to 4 cutoff 3.2 on `mega_line`, SHAPE SINE 3.0 on `sine_pluck`, MULTI gain 0.75 on `sci_fi_80s`. `--synth-fw-cutoff` removes the cutoff factors. A default fitted to a clip will beat a switch on that clip; it is not an independent test.

**Unknown velocity.** Silk Pad has filter envelope velocity on. The clip replay plays every note at velocity 100 (ASSUMED). Silk Pad held note, 3 to 8 kHz share with `cut` minus the default at velocity 100:

| Key | v20 | v40 | v60 | v80 | v100 | v127 |
|---|---:|---:|---:|---:|---:|---:|
| 48 | -6.9 | -5.4 | -2.0 | +4.0 | +12.8 | +19.2 |
| 60 | -5.6 | -4.5 | -1.8 | +3.4 | +11.3 | +17.5 |

The guard reports brilliance against hardware of +2.2 dB for the default and +15.4 dB with the switch, a difference of 13.2 dB, which these renders reproduce at velocity 100. The firmware path would match the recording's brilliance (2.2 dB under the default) at a velocity of about 55 to 60. **Not shown:** the velocity the presenter played. This is a sensitivity on a held note, not the clip's notes, and nothing was tuned to it.

## 4. Laser zap (`ag_zap_saw`)

The validation set renders it as a hand-built layer with `filter: lp24`, `res: 1.0` and no firmware rate words. The panel reads filter type **LP M** ([audible-genius-synth-lessons](audible-genius-synth-lessons.md) s2), which is the firmware's ladder (`kFltType` 2). The patch was rebuilt as a program (cutoff knob 59, resonance 93, envelope amount 98, decay knob 69, velocity off) so the LLE can play it (G4, velocity 100):

| Filter type | `def` | `cut` | `six` |
|---|---:|---:|---:|
| LP24, colour gap (dB) | 6.1 | 2.2 | 2.6 |
| LP M, colour gap (dB) | 12.8 | 12.3 | 11.7 |

Resonance peak with LP M (kHz):

| Time after onset (s) | 0.05 | 0.125 | 0.30 | 0.45 | 0.80 |
|---|---:|---:|---:|---:|---:|
| Recording (lessons note s3.1) | 8.0 | 5.0 | 2.0 | 1.2 | |
| LLE | 13.0 | 13.0 | 7.6 | 3.4 | 1.1 |
| Native `six` | 10.2 | 10.2 | 6.7 | 3.4 | 1.1 |

- From 0.45 s native follows the LLE. Above about 10 kHz native stops short. ASSUMED cause: the ladder pole is matched at the 48 kHz host rate (D337), the chip runs at 86.8 kHz.
- The LLE is brighter than the recording, so porting more of the firmware cannot close this clip. Candidates, none tested against hardware: filter velocity on in the presenter's patch, a panel value read wrongly, or a fault in the chip model.
- The validation entry is left as it is. Changing it moves the guard's baseline and the clips are needed to re-score.

## 5. The four programs that get worse

PR 1558's "all six" is **not** the census set. It is `--synth-fw-cutoff --synth-stage-unison --synth-fm-unison --synth-stage3 --synth-oracle --synth-filter-drive`. Re-run on `main` plus PR 1558, note 60 velocity 100 held 1.19 s. Level gap in dB (`dry` = effects off, `wet` = effects on):

| Program | Fx | Default | All six | Cutoff alone | All six + `--synth-fw-fm` |
|---|---|---:|---:|---:|---:|
| Super Org Punch | dry | +1.7 | -1.8 | +0.6 | -1.8 |
| Rich FM Pad Whl | dry | +3.9 | -6.2 | +3.0 | 0.0 |
| FM Harpies | dry | +4.6 | -4.0 | +4.5 | -4.6 |
| 5th Poly Arp | dry | -0.7 | -19.0 | -0.8 | -19.0 |
| Super Org Punch | wet | +3.9 | -0.3 | -1.3 | -0.3 |
| Rich FM Pad Whl | wet | -0.3 | -7.1 | -1.6 | -4.2 |
| FM Harpies | wet | -0.2 | -9.2 | -0.1 | -9.7 |
| 5th Poly Arp | wet | -0.2 | -18.5 | -0.3 | -18.5 |

| Program | Cause |
|---|---|
| Rich FM Pad Whl, FM Harpies | The set lacks `--synth-fw-fm`, so FM plays the placeholder, and `--synth-oracle`'s coupled P rows lower it about 8 dB. With `--synth-fw-fm` colour improves (Rich FM 17.5 to 3.2, Harpies 13.4 to 6.2 dry). The wet default is near zero because an effects-path offset of about -4 dB cancels a dry error of about +4 dB; the offset is the same with and without the switches |
| 5th Poly Arp | Two level laws stack: `--synth-oracle` alone -8.7 dB and `--synth-stage-unison` alone -10.5 dB (dry). Stage unison also makes it 17 dB wider than the LLE. Open: a fault in the stage unison or coupled rows for this SHAPE wave |
| Super Org Punch | Reproduces only **without** the OS wave tables (wet -1.5 to +3.9 dB, PR table -1.9 to +7.0): SUPER 2..4 then read the boot wavetable. With the tables colour improves (wet 13.6 to 5.6, dry 12.4 to 4.0) |

## Reproduce

Image directory and base EEPROM: [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6. Then `lle_census_native <programs.ns4b> <dir> --event 1500:on:NOTE:VEL --event 9500:off:NOTE --ticks 14000 [switches] --tag .NAME` for each variant, and for the oracle `lle_full_census.run_oracle(..., "dry", script=[...])` with the same events. The programs can be read from the factory backup URL with HTTP range requests (the file is a stored zip; `Program/` is one block of 360 KB), so the 3 GB download is not needed.

## Implications

- `--synth-fw-cutoff` should be judged against the LLE. The 17-clip guard cannot decide it while its default carries factors fitted to its own clips and its velocities are guesses. The D1296 guard result stands and no default changes here.
- Running `tools/synth_validate.py` or a census without `NS4_WAVE_TABLES` changes SUPER, and drive levels change with it.

## Follow-ups

- A hardware recording with a known velocity (Silk Pad, one note at several velocities) would settle section 3.
- Laser zap: compare the LLE ladder with a recording at known settings.
- 5th Poly Arp: `--synth-stage-unison` on a SHAPE wave with Unison 3 against the LLE.
- Filter Bank Ld: band pass colour gap of 7 to 17 dB in every variant.
- Ladder24 above 10 kHz at a 48 kHz host.
- 80s Sci-Fi: level with drive and the makeup gain against the LLE, filtered against unfiltered.

The last four were followed up on 2026-12-26: [synth-lane-phases](synth-lane-phases.md).
