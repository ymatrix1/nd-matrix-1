# Programs on which the output limiter acts

- **Checked:** 2026-12-24 (branch `feat/output-limiter` on `main` @ `52634fb2`; Linux cloud session)
- **Sources:** factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` in the git-ignored `.reference/` (official download, untrusted data; only the derived numbers below are versioned), `program_sweep`
- **Question:** On which factory programs would the output clip, so the limiter ([output-limiter](../specs/output-limiter.md), D1492) acts, and is the output unchanged on the others?

## Method

```bash
cargo run --release -p nord-tools --bin program_sweep -- <bank.ns4b>                      # 4 notes 48 55 64 72, velocity 100
cargo run --release -p nord-tools --bin program_sweep -- <bank.ns4b> --notes 36,40,43,48,52,55,60,64,67,72,84 --velocity 127
```

96,000 frames at 44.1 kHz, notes held for three quarters. `clamped_frames` counts the frames that would clip; the limiter acts exactly when it is above zero. The bank was rendered in chunks of 8 programs: one process for the whole bank runs out of memory on a 16 GB host.

## Result

| Check | Default engine | `--firmware-all --firmware-routing` |
|---|---|---|
| Programs with no over (4 notes) | 372 of 384 | 366 of 384 |
| Of those, peak and RMS identical to `main` | 372 of 372 | 366 of 366 |
| Programs on which the limiter acts, 4 notes | 12 | 18 |
| Programs on which the limiter acts, 11 notes | 92 | 108 |
| Highest output peak, any program, either chord | 1.0 | 1.0 |
| Would-clip counter against `main` (4 notes) | equal on 384 of 384 | equal on 384 of 384 |

`render_hash` against `main`: the engine, synth, organ and piano segments are bit identical; the FX segment, which goes over full scale, differs from its first over (sample 2084 of the segment).

## Programs, default engine

Percent of the 96,000 frames that would clip. Ordered by the 4-note chord, then by the 11-note chord.

| Program | Engines in the active scene | 4 notes v100 (%) | 11 notes v127 (%) |
|---|---|---|---|
| F Synth Clarinet | Synth | 0.5 | 4.6 |
| F Unclocked Pad | Synth | 0.1 | 0.1 |
| F Patch Fields | Piano+Synth | 0.1 | 1.6 |
| C Farfisa II | Organ+Synth | 0.1 | 0.6 |
| C Ice Pad | Synth | 0.1 | 1.9 |
| A Bubbles Mk I | Piano | 0.0 | 0.4 |
| A Felt Upright | Piano | 0.0 | 0.1 |
| C Samba Mk II | Piano | 0.0 | 0.7 |
| A Classic Wurly | Piano | 0.0 | 0.4 |
| C C and G | Piano | 0.0 | 0.3 |
| B Studio Keys 1 | Piano | 0.0 | 0.9 |
| A B3 Shade | Organ | 0.0 | 15.2 |
| C Digi Heaven | Piano+Synth | 0 | 1.9 |
| A Digi Keys Pad | Piano+Synth | 0 | 1.1 |
| A J3 Open Sky | Piano+Synth | 0 | 0.9 |
| B Piano Room | Piano | 0 | 0.8 |
| F Fat Wheel | Synth | 0 | 0.7 |
| B Q and A | Piano | 0 | 0.7 |
| F Wooden Queen | Piano+Synth | 0 | 0.5 |
| E Solo Flute | Synth | 0 | 0.5 |
| C Syn Flute | Synth | 0 | 0.4 |
| E Fast Octaves | Synth | 0 | 0.3 |
| A Spin EP Whl | Piano | 0 | 0.3 |
| B Solo n Walk B3 | Organ | 0 | 0.3 |
| F Necklace Upright | Piano+Synth | 0 | 0.2 |
| F Chamber Upright | Piano | 0 | 0.2 |
| B Velvet Strings | Piano+Synth | 0 | 0.2 |
| D Lush Synth Str | Synth | 0 | 0.2 |
| B Ballad Layer Whl | Organ+Piano+Synth | 0 | 0.2 |
| F Bell Pad | Synth | 0 | 0.2 |
| C TapePiano AT | Piano+Synth | 0 | 0.2 |
| F 90s Organ | Organ+Synth | 0 | 0.2 |
| D Grand Strings | Piano+Synth | 0 | 0.1 |
| E Ready ta Scream | Organ | 0 | 0.1 |
| A Velvet Grand | Piano | 0 | 0.1 |
| C Piano Str Pad | Piano+Synth | 0 | 0.1 |
| A Astoria Grand | Piano | 0 | 0.1 |
| E Sub Surface | Piano+Synth | 0 | 0.1 |
| A White Grand | Piano | 0 | 0.1 |
| B Felt Soft Str | Piano+Synth | 0 | 0.1 |
| B Koln Grand | Piano | 0 | 0.1 |
| A NS4 Palette | Organ+Piano+Synth | 0 | 0.1 |
| E Affection Whl | Piano+Synth | 0 | 0.1 |
| A Aeon Pad Whl | Synth | 0 | 0.1 |
| B HiFi Grand Str | Piano+Synth | 0 | 0.1 |
| A Grand Pad | Piano+Synth | 0 | 0.1 |
| D Rich FM Pad Whl | Synth | 0 | 0.1 |
| D Jealous Upright | Piano | 0 | 0.1 |
| B B3 Dual Samba | Organ | 0 | 0.1 |
| B Grand Vibra Bs | Piano+Synth | 0 | 0.1 |
| F Concert Grand | Piano | 0 | 0.1 |
| C Royal Grand 3D | Piano | 0 | 0.0 |
| D Rose Synth Piano | Synth | 0 | 0.0 |
| A Momentum Whl | Piano+Synth | 0 | 0.0 |
| D Amber Upright | Piano | 0 | 0.0 |
| D Innocense | Piano+Synth | 0 | 0.0 |
| B Hi-Fi Grand | Piano | 0 | 0.0 |
| C Powerful Upright | Piano | 0 | 0.0 |
| D Slightly Detuned | Piano | 0 | 0.0 |
| E Wah EP Ondre J | Piano | 0 | 0.0 |
| A Pearl Upright | Piano | 0 | 0.0 |
| E Pillow Fight | Synth | 0 | 0.0 |
| C Santoor Pluck | Synth | 0 | 0.0 |
| F Dreamy Syn Tines | Synth | 0 | 0.0 |
| F Bright Bambino | Piano | 0 | 0.0 |
| B Soul Bass Split | Piano+Synth | 0 | 0.0 |
| E Square Shape Pad | Synth | 0 | 0.0 |
| A Supreme Mdrn Whl | Synth | 0 | 0.0 |
| F Bell Strings | Synth | 0 | 0.0 |
| D Ice Grand | Piano | 0 | 0.0 |
| E J3 Grand Layers | Piano+Synth | 0 | 0.0 |
| E Velour Uprights | Piano | 0 | 0.0 |
| F EP Steps | Piano+Synth | 0 | 0.0 |
| D Memory Glitch | Synth | 0 | 0.0 |
| D Rotor Clav | Piano | 0 | 0.0 |
| D CP Chorus Grand | Piano | 0 | 0.0 |
| A Glowing Amber | Piano | 0 | 0.0 |
| D Rehearsal Pipes | Organ+Synth | 0 | 0.0 |
| D Rotor EP | Piano | 0 | 0.0 |
| F B3 Meditation II | Organ+Synth | 0 | 0.0 |
| D Vibraphone Whl | Piano | 0 | 0.0 |
| E Cinema Rise | Synth | 0 | 0.0 |
| A 70s Phase Mk I | Piano | 0 | 0.0 |
| C Vintage Pan Mk I | Piano | 0 | 0.0 |
| E Lost Cause EP | Piano | 0 | 0.0 |
| B Coral Whl | Synth | 0 | 0.0 |
| A Pinky Lead | Piano+Synth | 0 | 0.0 |
| F B3 Praise Bass | Organ | 0 | 0.0 |
| F Rich Velvet | Piano | 0 | 0.0 |
| A Silver Rush | Piano+Synth | 0 | 0.0 |
| D Upright Bass | Synth | 0 | 0.0 |
| E Widthh | Synth | 0 | 0.0 |

## Implications

- The 4-note rows are loud enough to reach full scale in ordinary playing: they are the first to look at when fixing the level staging (OQ59, OQ20, OQ24).
- While the limiter acts these programs sound quieter than on `main`, where they were cut.

## Follow-ups

- Level staging of the programs above (organ and piano level beans).
- Hold and release by ear.
