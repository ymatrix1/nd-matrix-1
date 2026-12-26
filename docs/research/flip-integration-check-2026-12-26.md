# Integration check of the defaults changed since 2026-12-24

- **Checked:** 2026-12-26, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** factory bank and OS update v1.66; `program_sweep` (four notes, velocity 100), `click_sweep`, `lle_full_census.py`, `lle_optin_levels.py`. Builds: `e309c5f7` (before #1525), `391bb0a3`, `9f30a2f6`, `2af1c33a`, `5a650d32`, `12a81fa5`, `43a9cf62`.
- **Question:** over the 384 factory programs, do the new defaults give silent programs, NaN, clamped frames, clicks or level jumps, and does the LLE agree with the biggest movers?

All numbers are **EMPIRICAL**: one deterministic run against the LLE, which is not the instrument. No hardware clip was available, so nothing here says that a default is right on the hardware.

## 1. Health

| Build | NaN / Inf | Silent | Clamped programs, frames (default mode) |
|---|---:|---:|---|
| `e309c5f7`, before the window | 0 | 0 | 12, 893 |
| `5a650d32` (#1525, #1452, #1467, #1486 in) | 0 | 0 | 3, 654 |
| `12a81fa5` (adds #1594, #1598) | 0 | 0 | 8, 762 |
| `43a9cf62` (adds #1586, #1588) | 0 | 0 | 8, 789 |
| `12a81fa5` with the #1621 placement on | 0 | 0 | 4, 659 |

**Nothing guarantees no clipping.** The master bus stops at full scale and counts the frames it clamps; the sweep plays four notes at velocity 100, so a harder or denser playing can clamp programs that read 0 here. Still clamping on `43a9cf62`: `Synth Clarinet` 476, `Farfisa II` 121, `Unclocked Pad` 84, `Wah EP Ondre J` 44, `Spin Wurly II` 33, `J3 E Pno Pad` 20, `Rotor EP` 6, `Vintage Pan Mk I` 5. Under `--firmware-all` `B3 Shade` clamps far more (1942 frames on `5a650d32`).

## 2. Attribution

| Change | Programs that change | Over 0.5 dB | 3 dB or more | Opt-outs reproduce the base |
|---|---:|---:|---:|---|
| #1525 pitch envelope | 38 | 5 | 0 | no opt-out |
| #1452 SUPER 2..4 tables | 6 | 4 | 2 | no opt-out |
| #1467 and #1486, eight switches | 267 | 172 | 124 | 384 of 384 equal `2af1c33a` |
| #1594 and #1598, three switches | 147 | 123 | 4 | 384 of 384 equal `5a650d32` |
| #1586 and #1588 | 384 | 4 | 0 | not checked |

## 3. Biggest movers against the LLE

Level gaps are native minus LLE in dB, DAC terms where the engine is a piano or organ. "Colour" is the third octave gap (lower is closer). For synth programs the LLE level scale is not absolute, so only the colour is read.

| Program | What changed (dB RMS) | PR | LLE agrees |
|---|---|---|---|
| `French Harpsi` | +10.7, release noise | #1594 | yes: tail over held level LLE +15, before -10, after +20 |
| `Cathedral Pipes` | -10.8 organ level, +4.8 pipe velocity | #1486 | not rendered (organ set below) |
| `Logical Wurly`, grands and uprights | -7.3 to -7.8 | #1486 | yes: 12 piano programs, median dry gap +7.0 before, +0.4 after (`Snappy D6` -9.5, was -8.0) |
| `B3 Praise Split`, `B3 Squabble` and six B3 | -7 organ level, +3.9 swell | #1486 | partly: median +3.8 before, -3.5 after; `Praise Split` -7.6 and `Squabble` -8.2 are now far under |
| `Snappy D6`, `Bounce Clav`, `24 Frames J3`, `Fan Club Piano`, `LoFi Piano`, `Distorted Whl II` | +3.6 to +5.5 | #1486 | **no**: wet gap +4 to +8 (`Bounce Clav` -3.8). #1621 adds the opt-in `--piano-fx1-front`; the default still has the gap |
| `Stereo Wah Clav`, `Wah EP Ondre J` | +2.5, +3.1 | #1486 | **no**: wet gap -7.1, -8.3. the #1621 switch improves the level and worsens the colour (open) |
| `Cinematic Grand`, `Perfect Grand`, `Midnight Upright`, `Vintage Pan Mk I`, `Spin Wurly II` | -2 to -5, release and Dyn Comp | #1594 | yes: clean pianos within 1.5 of the LLE (were 5 to 8 over); tails close |
| `Super Org Punch` | +7.5 | #1452 | yes: colour 18.4 to 13.6 |
| `Dance Lead` | -4.0 | #1452 | yes on colour: 15.7 to 9.7 |
| `Scream Lead AT` | -1.2 | #1452 | yes on colour: 12.1 to 7.4 |
| `Lush Pluck Whl` | -0.7 | #1452 | **no** on colour: 10.1 to 12.1 (its SUPER 4 layer showed no stage run in the LLE, #1452) |
| `Steam Piano`, `Sub Surface` | +0.7, -0.3 | #1525 | yes on dry colour: 26.0 to 20.3, 11.9 to 10.0 |
| `Santoor Pluck`, `Chrome Layer`, `Digi Heaven`, `Syn Flute`, `Digi Keys Pad` | -0.8 to +2.1 | #1525 | neutral: colour moves under 1.5 |
| `CP Chorus Grand` and other Mod 2 programs | under 1.3 | #1467 | not rendered |

## 4. Clicks

`click_sweep` over the 384 programs (bean ns4-clkf, #1622). Counts are events of the detector, many of them just over its 0.02 threshold.

| Compare | Programs with a click | Frames that would clip | Note |
|---|---|---|---|
| `e309c5f7` to `2af1c33a`-equivalent (#1525, #1452) | 340 to 338 | 246829 to 247570 | 16 programs gain, 14 lose; `Circus Box` +12 and `Lyle Lead J3` +7 retrigger events, sizes up to 0.032 |
| Eight switches off to on (`5a650d32`) | 338 to 337 | 247570 to 184171 | 65 gain, 140 lose; `Piano Soft Orch` +40 retrigger events of 0.022 (from `--firmware-piano-fx1`) |
| `5a650d32` to `12a81fa5` | 337 to 336 | 184171 to 183147 | 19 gain, 29 lose |
| `12a81fa5` to `43a9cf62` (#1586, #1588) | 336 to 246 | 183147 to 193752 | `params` events 834 to 153; `retrigger` gains on `Bass Chorus Whl` +38, `Lyle Lead J3` +31, `Circus Box` +16; new on `Leaky Stabs II`, `Texas Nights J3`, `Rich FM Pad Whl` |

## Implications

- One clear bug: the placement of the piano FX1 word. #1621 (draft) carries the fix as the opt-in `--piano-fx1-front`; the default is unchanged and making it the default needs the owner.
- #1586 removes most parameter change clicks. The new retrigger events after it and #1588 were not attributed between the two.
- No constant was tuned and no default was reverted.

## Follow-ups

1. Probe the input bus of the envelope wah in the LLE (#1621 open item).
2. Run this check again when the five synth switches (#1595) merge: it was open when this ran.
3. The hardware clips (owner): none of these numbers is against the instrument.
