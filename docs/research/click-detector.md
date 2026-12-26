# Clicks on the factory programs

- **Checked:** 2026-12-24 (branch `test/click-detector` on top of the output limiter, D1492; Linux cloud session)
- **Sources:** factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` in the git-ignored `.reference/` (official download, untrusted data; only derived numbers are versioned), `click_sweep` ([click-detector](../specs/click-detector.md))
- **Question:** Which programs click under dense playing, pedal, voice stealing and changes made while they sound, and what is the probable cause?

## Result

| Measure | Value |
|---|---|
| Programs rendered | 384, six scenarios each, engine defaults, 48 kHz |
| Programs with at least one finding | 343 |
| Findings | 2884, all jumps; no dead stop (cut) |
| Programs that would clip, by scenario | chords 94, pedal 77, steal 88, retrigger 0, program 203, params 46 |

A finding is a jump the detector sees, not a confirmed audible click: nothing here was listened to.

## Causes, worst first

Order: size of the jump, how many programs, and how often it happens in normal playing. "Probable cause" comes from the code path of the action before the jump; no fix was tried, so none is proven.

| # | Cause | Programs | Median jump | Largest | Probable cause | Fix |
|---|---|---|---|---|---|---|
| 1 | Program change | 154 | 0.249 | 1.656 | `apply_program` swaps parameters, FX and levels in one frame under sounding voices | medium: a short fade out, load, fade in |
| 2 | Volume step | 285 | 0.112 | 0.949 | the volume pedal gain (CC 7) is applied unsmoothed (`master_volume_gain`) | small: ramp the gain over a few ms |
| 3 | Layer fader step | 27 | 0.130 | 0.451 | `layer_levels` is read directly into the mix gain | small: the same ramp, per layer |
| 4 | Same note struck again | 37 | 0.037 | 0.366 | synth: the voice of the note is reused in place (`trigger_voice`), cutting what it was playing | medium: fade the old voice out |
| 5 | Voice stealing | 35 | 0.083 | 0.267 | the stolen voice stops at once | medium: a short fade before reuse |
| 6 | Cutoff jump | 16 | 0.219 | 0.814 | a large CC 74 step moves the filter at once | medium: smooth the cutoff (check the firmware smoother first) |
| 7 | Compressor amount step | 34 | 0.035 | 0.089 | the master compressor amount steps the makeup gain | small: ramp the gain |
| 8 | Note on | 82 | 0.080 | 0.386 | mixed: sharp attacks of the sounds themselves and voice restarts | listen first |
| 9 | Other / steady | 43 | 0.064 | 0.319 | not traced | listen first |

Jumps are in full-scale units (1.0 = 0 dBFS). The `params` steps are single large MIDI messages; a real pedal or knob sends smaller steps, so V, L, F and C are heard as zipper noise there.

## The limiter's own share

The same run with `--legacy-output-limiter` finds 2838 jumps against 2884 with the limiter. 50 jumps appear only with it (median 0.12, largest 0.55), all in renders that go over full scale; 4 appear only without it. The largest are at program changes and new notes, where the hard clip flattens the wave around the jump. This run does not separate jumps the clip hid from jumps the limiter made. An earlier instant attack did make its own (a gain step in the other channel of the pair) and was changed to 0.5 ms.

## Programs

Largest jump per program and cause: P = program change, V = volume step, L = layer fader step, R = same note struck again, S = voice stealing, F = cutoff jump, C = compressor amount step, N = note on, O = other / steady.

| Program | Largest | Causes (largest jump each) |
|---|---|---|
| D Ice Grand | 1.66 | P 1.66, V 0.13 |
| B Sync Pulse Whl | 1.21 | P 1.21, V 0.48, R 0.11, C 0.06, O 0.03 |
| C Vintage OB Pad | 1.20 | P 1.20, V 0.17 |
| D Marimba Pad Whl | 0.99 | P 0.99, V 0.05 |
| C Farfisa II | 0.95 | V 0.95 |
| F Eddie OB | 0.83 | P 0.83 |
| D Sidechain String | 0.83 | P 0.83, V 0.04, R 0.02, N 0.18 |
| F Chop Sync Whl | 0.81 | F 0.81 |
| B Q and A | 0.81 | P 0.81, V 0.50, C 0.05, N 0.12, O 0.18 |
| A Silverface Mk I | 0.80 | P 0.80, V 0.04 |
| B PWM Pan Pad | 0.78 | P 0.74, R 0.05, F 0.78, O 0.03 |
| F Felt Tines | 0.77 | P 0.77, V 0.22 |
| B Cinematic Grand | 0.75 | P 0.75, V 0.11 |
| D HP Splash Whl | 0.75 | P 0.75 |
| B FM Cloud Whl | 0.73 | P 0.73, V 0.13 |
| F FM Keys Pad Whl | 0.73 | F 0.73 |
| B Favorite Video | 0.71 | P 0.71, V 0.25, S 0.04, N 0.05 |
| F Patch Fields | 0.69 | P 0.69, V 0.11 |
| B Taped Wurly | 0.69 | P 0.69, V 0.17 |
| E Ready ta Scream | 0.66 | P 0.66, V 0.34, L 0.41, C 0.09 |
| F Ostinato Whl | 0.65 | F 0.65, N 0.02 |
| D Rich FM Pad Whl | 0.62 | P 0.62, S 0.11 |
| B Strings Trem Whl | 0.62 | P 0.62, V 0.15 |
| A NS4 Palette | 0.59 | P 0.59, L 0.22 |
| C Lush Pluck Whl | 0.59 | R 0.05, F 0.59, N 0.07 |
| E Pushed Twin Mk I | 0.57 | P 0.57, V 0.03 |
| B Heart Strings II | 0.57 | P 0.57 |
| E Steam Piano | 0.56 | P 0.56, V 0.11 |
| E PineScape Synth | 0.55 | P 0.55, V 0.14, N 0.04, O 0.14 |
| C Chord N Melody | 0.55 | P 0.55, V 0.09 |
| B 12 Strings Pad | 0.55 | P 0.55 |
| C Horn Room | 0.54 | P 0.54 |
| D Rose Synth Piano | 0.54 | P 0.54, R 0.05, N 0.06, O 0.04 |
| A Aeon Pad Whl | 0.54 | P 0.54, V 0.25, N 0.06, O 0.04 |
| A Mega Line Whl | 0.54 | P 0.54, N 0.13 |
| F Bell Pad | 0.53 | V 0.53, R 0.07, N 0.08 |
| F B3 Meditation II | 0.52 | P 0.52, V 0.33 |
| B Solo n Walk B3 | 0.51 | V 0.51, L 0.23 |
| A Intense Score | 0.51 | P 0.51, V 0.08, R 0.09 |
| F Big Synth Whl | 0.51 | P 0.51 |
| D Memory Glitch | 0.50 | P 0.50, V 0.23, C 0.05, N 0.04, O 0.24 |
| E Spin Wurly II | 0.48 | P 0.48, V 0.21, C 0.02 |
| F Fat Wheel | 0.47 | V 0.47, R 0.07, N 0.08, O 0.06 |
| E J3 Split Special | 0.47 | V 0.47, C 0.04 |
| B Logical Wurly | 0.47 | P 0.47, V 0.13, S 0.27, N 0.15 |
| A B3 Shade | 0.45 | P 0.12, V 0.45, L 0.45 |
| E Hybrid Knock EP | 0.45 | P 0.45, V 0.16, C 0.02 |
| F Cassette Pad AT | 0.44 | P 0.25, V 0.44, N 0.04 |
| E Babylon EP Whl | 0.43 | P 0.43, V 0.25 |
| A Spin EP Whl | 0.42 | P 0.27, V 0.42 |
| A 70s Phase Mk I | 0.41 | P 0.41, V 0.05 |
| D 3 Vlns Mellotron | 0.40 | P 0.40 |
| A Believer | 0.40 | V 0.10, F 0.40 |
| B B3 Dual Samba | 0.40 | V 0.40, L 0.07 |
| B Waits Upright | 0.40 | P 0.40, V 0.15 |
| F Synth Clarinet | 0.40 | P 0.34, V 0.40, R 0.07, O 0.19 |
| B HiFi Grand Str | 0.40 | P 0.40 |
| C Samba Mk II | 0.39 | V 0.22, C 0.03, N 0.39, O 0.09 |
| F Resonant Peaks | 0.38 | P 0.38 |
| A Classic Wurly | 0.38 | V 0.21, N 0.38, O 0.16 |
| A Bubbles Mk I | 0.38 | P 0.17, V 0.38, N 0.18, O 0.12 |
| A Space Drama II | 0.37 | P 0.37, V 0.06, L 0.10 |
| E Slow Octaves | 0.37 | P 0.37, V 0.11 |
| D Danceflr Peak MW | 0.37 | R 0.37 |
| E Helium Whl | 0.36 | V 0.29, N 0.36, O 0.28 |
| D Soft Vocal | 0.36 | P 0.36, V 0.03, R 0.07 |
| E Pillow Fight | 0.36 | P 0.36, V 0.21, S 0.27, C 0.04, O 0.04 |
| C Saw Horn | 0.35 | P 0.35, V 0.10, S 0.08, N 0.30 |
| C Stage Pianos 1 | 0.35 | P 0.35, V 0.08 |
| F Unclocked Pad | 0.35 | V 0.35, N 0.18, O 0.03 |
| B Cathedral Pipes | 0.35 | P 0.35, V 0.08, L 0.21 |
| F Synth Orchestra | 0.34 | V 0.34 |
| D Phil Pad | 0.34 | V 0.12, N 0.34 |
| D Dyno Chorus Mk I | 0.34 | P 0.34, V 0.24 |
| E J3 White Grand | 0.34 | P 0.34, V 0.07 |
| F Shiny Synth Keys | 0.33 | V 0.33, O 0.06 |
| D Rehearsal Pipes | 0.33 | V 0.33, L 0.14 |
| E Swell Saws | 0.33 | N 0.33 |
| D Pno Brass Punch | 0.33 | P 0.12, V 0.16, F 0.33 |
| A Pinky Lead | 0.33 | V 0.33 |
| A The Gospel II | 0.32 | V 0.32, L 0.27 |
| A B3 Praise Split | 0.32 | V 0.32, L 0.18 |
| E Gospel 1993 | 0.32 | P 0.18, V 0.13, O 0.32 |
| F DistantGrand | 0.32 | P 0.32, V 0.32 |
| D Bell Collection | 0.32 | P 0.32, V 0.06 |
| D Jealous Upright | 0.31 | P 0.31, V 0.18, C 0.02 |
| B Chrome Layer | 0.31 | P 0.08, V 0.22, C 0.04, N 0.31 |
| C Ice Pad | 0.31 | V 0.31 |
| B Ballad Layer Whl | 0.31 | V 0.31, L 0.05, C 0.04, O 0.08 |
| C Pop Brass 3 | 0.31 | P 0.31, V 0.09 |
| A Horizon Whl | 0.31 | P 0.31, R 0.02, N 0.05 |
| D Rotor EP | 0.30 | V 0.30 |
| A Mm-Oh Choir Whl | 0.30 | V 0.18, N 0.30 |
| A Crunch Synth | 0.30 | P 0.30, V 0.03, R 0.03 |
| E Solo Flute | 0.30 | P 0.30, V 0.23, N 0.14 |
| D CP Chorus Grand | 0.29 | P 0.29, V 0.10, C 0.02 |
| B Studio Keys 1 | 0.29 | V 0.29, O 0.16 |
| E Brass and Wind | 0.29 | P 0.29, V 0.15 |
| D Vibraphone Whl | 0.29 | P 0.29, V 0.06 |
| E Big White Scape | 0.29 | V 0.29, S 0.04 |
| D Finger Bass | 0.29 | P 0.28, V 0.29, N 0.05 |
| E Velour Uprights | 0.29 | P 0.29, V 0.23 |
| E Forlorn Whl | 0.28 | P 0.28, V 0.04, R 0.03 |
| F Old Room Upright | 0.28 | P 0.28, V 0.06 |
| A Shimmer Upright | 0.28 | P 0.28, V 0.12, S 0.09, O 0.13 |
| F Chamber Upright | 0.27 | V 0.07, N 0.27 |
| D Innocense | 0.27 | P 0.27, V 0.09 |
| F Synth Engine | 0.27 | V 0.09, S 0.13, N 0.14, O 0.27 |
| E RoomUpright Whl | 0.27 | P 0.27, V 0.03 |
| A Astoria Grand | 0.27 | P 0.26, V 0.14, S 0.11, N 0.27 |
| F Unstable CP | 0.27 | P 0.27, V 0.16 |
| E B3 Squabble | 0.27 | P 0.27, V 0.10, L 0.12 |
| E Solo Trumpet | 0.26 | V 0.26 |
| C Ultimate Ballad | 0.26 | P 0.26, V 0.18 |
| F Moving Chords | 0.26 | S 0.11, N 0.24, O 0.26 |
| F 5th Poly Arp | 0.26 | V 0.26, S 0.03 |
| B Soft Mk I | 0.25 | V 0.25 |
| D Studio Keys 2 | 0.25 | P 0.25, V 0.06 |
| C J3 Warm 80s Brs | 0.25 | V 0.25, C 0.04, N 0.02 |
| C Dyno Pan Mk I | 0.24 | P 0.24, V 0.08 |
| A 12dB Sweep | 0.24 | R 0.24 |
| E Lost Cause EP | 0.24 | P 0.24, V 0.08 |
| D Dramatic Opening | 0.24 | V 0.24, O 0.18 |
| C Phased Out Wurly | 0.24 | P 0.24, V 0.13, N 0.11 |
| F Gravity Whl | 0.24 | P 0.24, V 0.09 |
| B J3 80 Underscore | 0.23 | V 0.23 |
| D Quintet Bass Spl | 0.23 | V 0.23 |
| E Breath Pad | 0.23 | R 0.23, N 0.08 |
| A Tiny Transistor | 0.23 | V 0.23, L 0.19 |
| C Piano Soft Orch | 0.23 | P 0.23, V 0.05, F 0.05, N 0.16 |
| F EP Steps | 0.23 | V 0.23, C 0.02, O 0.07 |
| F FM Harpies | 0.22 | P 0.22 |
| C Cool Vibe Mk I | 0.22 | V 0.22, O 0.06 |
| D Perfect Grand | 0.22 | P 0.22, V 0.08 |
| C LoFi Piano | 0.22 | P 0.22, V 0.12 |
| F Hip split | 0.22 | V 0.04, R 0.02, S 0.06, F 0.22 |
| B Coral Whl | 0.22 | V 0.22 |
| C Melody Pearls | 0.21 | P 0.21, O 0.16 |
| B Continuo | 0.21 | P 0.21, V 0.12, N 0.15 |
| C Ghost Melody | 0.21 | P 0.12, V 0.21 |
| D Sweet EP Pad | 0.21 | P 0.21, V 0.17, N 0.04 |
| C Syn Flute | 0.21 | P 0.21, V 0.11, N 0.05, O 0.06 |
| F Wooden Queen | 0.21 | V 0.21, S 0.17, C 0.05, N 0.10, O 0.11 |
| C Orchestra Pd Whl | 0.21 | V 0.03, F 0.21, N 0.06 |
| E Topliner | 0.21 | V 0.21 |
| F Clean Marimba AT | 0.20 | P 0.20, V 0.03 |
| E J3 Grand Layers | 0.20 | V 0.04, L 0.20, C 0.04 |
| F B3 Praise Bass | 0.20 | V 0.20, L 0.16, C 0.04 |
| A Grand Pad | 0.20 | P 0.20, V 0.19, S 0.12 |
| E Sine Rain Pad | 0.20 | V 0.20, C 0.06 |
| B B3 Bassline | 0.20 | V 0.20, L 0.04, C 0.04, O 0.06 |
| C Flautando Pad | 0.19 | V 0.19, C 0.03 |
| A String Quintet | 0.19 | V 0.19 |
| E B3 Synth Layer | 0.19 | V 0.19 |
| C EP Chop Whl | 0.19 | V 0.19 |
| F Plucked EP | 0.19 | V 0.19 |
| F Time Warp Saw | 0.19 | V 0.19 |
| A Felt Upright | 0.18 | P 0.08, V 0.18, S 0.13, N 0.08, O 0.08 |
| B Frozen Time Whl | 0.18 | P 0.18, V 0.04 |
| F Analog PWM | 0.18 | P 0.18, R 0.04, S 0.05, N 0.04 |
| C B3 70s Rock | 0.18 | L 0.18 |
| A B3 Chords n Solo | 0.18 | P 0.07, V 0.18, L 0.10, C 0.03 |
| D Dynamic Orch | 0.18 | V 0.18, R 0.04 |
| F Forever Split | 0.18 | V 0.18, S 0.03, C 0.04 |
| D Upright Bass | 0.18 | V 0.05, S 0.09, N 0.18 |
| E Church Layer 1 | 0.18 | V 0.18, L 0.12 |
| E Horns n Strings | 0.18 | V 0.18 |
| E J3 Electric Pno | 0.18 | P 0.18, V 0.11 |
| B Dark Matter Mk I | 0.18 | V 0.18, O 0.02 |
| A B3 Jazz Split | 0.18 | P 0.17, V 0.18, L 0.10, C 0.04 |
| C Rising Sun | 0.17 | P 0.17 |
| F Rudiments | 0.17 | V 0.17 |
| F Dreamy Syn Tines | 0.17 | V 0.17 |
| D Glow Chords Whl | 0.17 | S 0.17, N 0.02 |
| B Dyn FM Keys | 0.17 | V 0.17 |
| C Crackle n Pd Whl | 0.16 | P 0.16, V 0.11 |
| C Pizz Quintet Spl | 0.16 | P 0.16, V 0.02, R 0.07, S 0.08 |
| D 70s CP Strings | 0.16 | V 0.09, R 0.02, N 0.16 |
| C Santoor Pluck | 0.16 | V 0.16 |
| E Wah EP Ondre J | 0.16 | P 0.16, V 0.14 |
| A Glowing Amber | 0.16 | V 0.16 |
| C Vintage Wurly | 0.16 | V 0.16 |
| D B3 Reggae | 0.16 | P 0.16, V 0.06, L 0.06 |
| E English Horn | 0.15 | P 0.12, V 0.15 |
| C Superior Sequel | 0.15 | V 0.15 |
| B Felt Soft Str | 0.15 | P 0.15, V 0.13, S 0.10, N 0.06, O 0.05 |
| C Digi Heaven | 0.15 | V 0.15 |
| C Vista Layer Whl | 0.15 | V 0.15, F 0.09 |
| F Pearl Str Fl Whl | 0.15 | V 0.15 |
| C C and G | 0.15 | V 0.15 |
| E Big Band Saws | 0.15 | P 0.05, V 0.15, N 0.12 |
| B Bass Chorus Whl | 0.15 | V 0.15, R 0.02, N 0.11 |
| B Piano Room | 0.15 | P 0.15, V 0.06 |
| A Vintage Vox J3 | 0.15 | L 0.15 |
| B Clav LFO Wah Whl | 0.15 | P 0.14, V 0.15 |
| B Choral Pad | 0.14 | P 0.14, N 0.02 |
| B Wind Section 1 | 0.14 | V 0.14, N 0.07 |
| A Dual Gates | 0.14 | V 0.14, N 0.06 |
| B Organ Pipe Mix | 0.14 | V 0.14 |
| B Marcus Solo J3 | 0.14 | P 0.14, V 0.08, N 0.09 |
| E Cut Trough Lead | 0.14 | S 0.10, N 0.14 |
| A M Lead Pad Split | 0.14 | P 0.10, V 0.14 |
| E Simple Tune | 0.14 | V 0.14 |
| F Symph Str Legato | 0.14 | V 0.14 |
| F Dynamic Trumpet | 0.14 | V 0.14 |
| D Nox Split | 0.14 | P 0.14 |
| F Glass Pad | 0.14 | V 0.14, O 0.02 |
| A J3 Open Sky | 0.14 | V 0.14 |
| D Dyno Stone Mk I | 0.14 | V 0.14 |
| F Silent Upright | 0.13 | P 0.13, V 0.09 |
| B Koln Grand | 0.13 | V 0.13 |
| C Hangar Choir | 0.13 | V 0.13, N 0.03 |
| C Royal Grand 3D | 0.13 | P 0.13, V 0.06 |
| B Hot Brass | 0.13 | V 0.13 |
| E Classic Syn Bass | 0.13 | V 0.13, N 0.12 |
| D Door Knob | 0.13 | L 0.13 |
| F Bright Bambino | 0.13 | P 0.13, V 0.07 |
| D Slightly Detuned | 0.13 | V 0.13 |
| E Wet Funk Syn Bs | 0.13 | V 0.13, C 0.02 |
| B Vintage Str Whl | 0.13 | V 0.13 |
| F Fresh Air Keys | 0.13 | V 0.13 |
| E J3 Soul Lead | 0.13 | V 0.13 |
| C LoveBallad Layer | 0.13 | P 0.13, V 0.09 |
| F OD Rock Bass | 0.13 | V 0.13 |
| D Super Org Punch | 0.12 | V 0.03, N 0.12 |
| C Gray Pad Whl | 0.12 | V 0.12, R 0.07, C 0.03, N 0.11, O 0.04 |
| E Vibra-Spin Whl | 0.12 | V 0.12 |
| B Wormhole Organ | 0.12 | V 0.12, L 0.10 |
| E Sub Surface | 0.12 | V 0.11, R 0.05, N 0.12 |
| C Powerful Upright | 0.12 | P 0.06, V 0.12 |
| B Str Big Band II | 0.12 | P 0.12, V 0.11, N 0.07 |
| C Vox Rising Sun | 0.11 | L 0.11 |
| E Big Felt Pad Whl | 0.11 | P 0.11, V 0.10 |
| D Cinematic Str II | 0.11 | V 0.11, N 0.09 |
| F Long EP Ondre J | 0.11 | V 0.11 |
| A Jazz Guitar II | 0.11 | P 0.11, V 0.07 |
| E 24 Frames J3 | 0.11 | V 0.11, S 0.06 |
| A B3 Old Forest | 0.11 | V 0.09, L 0.11 |
| C TapePiano AT | 0.10 | V 0.10 |
| E Wind Section 2 | 0.10 | V 0.10, R 0.03, N 0.09 |
| B Marimba | 0.10 | P 0.10, V 0.04, S 0.04 |
| F Taped Section | 0.10 | V 0.10 |
| C Velvet Bop | 0.10 | P 0.09, V 0.06, S 0.10 |
| A Pearl Upright | 0.10 | P 0.09, V 0.10 |
| A Digi Keys Pad | 0.10 | V 0.10, C 0.02 |
| D Rotor Clav | 0.10 | P 0.09, V 0.10 |
| C Night Gaunts Whl | 0.10 | O 0.10 |
| A Sine-Saw Plk Whl | 0.10 | P 0.10, V 0.04, R 0.03, N 0.05 |
| A Supreme Mdrn Whl | 0.10 | V 0.10 |
| B Newschool Old J3 | 0.10 | V 0.08, S 0.07, N 0.10 |
| D White Chorus | 0.10 | P 0.10, V 0.03 |
| F Concert Grand | 0.09 | P 0.09, V 0.05 |
| F Aerial Gaze | 0.09 | V 0.03, N 0.09 |
| C Gravity Pattern | 0.09 | V 0.09 |
| A In Stereo Mk I | 0.09 | P 0.09, V 0.08 |
| A Sidechain Whl II | 0.09 | V 0.09 |
| B Hybrid Strings 2 | 0.09 | P 0.09 |
| B Grand EP Whl | 0.09 | V 0.09 |
| E J3 HardPan 80 EP | 0.09 | P 0.06, V 0.09 |
| A Oo Pad Whl | 0.09 | V 0.09, S 0.08, F 0.02, N 0.04 |
| B Soul Bass Split | 0.09 | P 0.09, V 0.08 |
| C Winter Breeze Db | 0.09 | P 0.08, V 0.09 |
| C Distorted Whl II | 0.09 | V 0.09 |
| C Vintage Pan Mk I | 0.09 | V 0.09 |
| D Amber Upright | 0.09 | P 0.09, V 0.07 |
| B Roto EP Ondre J | 0.08 | V 0.08 |
| A Boxxx | 0.08 | V 0.08, C 0.02 |
| D Arctic Choir Whl | 0.08 | V 0.08, C 0.05 |
| A Soft Padding Whl | 0.08 | P 0.04, V 0.08, N 0.03 |
| B Unity Whl | 0.08 | S 0.08, N 0.03, O 0.02 |
| C Allround Lead | 0.08 | P 0.08, V 0.08 |
| D Flute Mellotron | 0.08 | V 0.03, S 0.08, N 0.06 |
| E Americana II | 0.08 | V 0.08, O 0.04 |
| A Midnight Upright | 0.08 | P 0.03, V 0.08, C 0.02 |
| A The Long Dark Whl | 0.08 | V 0.08, C 0.02 |
| C Lyle Lead J3 | 0.08 | S 0.08 |
| F Atmos Lead Whl | 0.08 | N 0.08 |
| F Strings and Saws | 0.08 | P 0.08, V 0.07, N 0.05 |
| E Felt Clouds | 0.08 | P 0.07, V 0.08 |
| E Flammable AT | 0.08 | V 0.08, C 0.02 |
| E Affection Whl | 0.08 | V 0.08 |
| F Cute Orchestra | 0.08 | V 0.08 |
| B Fan Club Piano | 0.08 | P 0.08, V 0.04 |
| E Worn Out Poly | 0.08 | V 0.08 |
| D Mellotron Voices | 0.08 | P 0.04, V 0.03, S 0.08, N 0.06 |
| A Phat 3 Osc MiniM | 0.08 | S 0.04, N 0.08 |
| C Daft Lead | 0.08 | S 0.08, N 0.06 |
| D Hera Pad Whl | 0.07 | N 0.04, O 0.07 |
| E Square Shape Pad | 0.07 | V 0.07, R 0.04, O 0.04 |
| B Velvet Strings | 0.07 | V 0.07 |
| D 16th Note Bass | 0.07 | P 0.07 |
| A Stereo Wah Clav | 0.07 | P 0.07, V 0.04 |
| B Chorus Caster | 0.07 | P 0.07, V 0.05 |
| B Detuned Fanfare | 0.07 | V 0.07, C 0.02, N 0.03 |
| B Grand Vibra Bs | 0.07 | V 0.07 |
| A Acoustic Guitar | 0.07 | V 0.07 |
| A Shoreline Whl | 0.07 | V 0.07, C 0.03 |
| A Tines Layer | 0.07 | V 0.07 |
| A Classic Wah Clav | 0.07 | P 0.07, V 0.04 |
| C Piano Str Pad | 0.07 | V 0.07 |
| B Live CP Grand | 0.06 | V 0.06 |
| F 1905 Orchestra | 0.06 | V 0.06 |
| A Smooth Lead | 0.06 | P 0.06, R 0.03, S 0.03, F 0.04, N 0.05 |
| E Vox Im Down | 0.06 | V 0.06 |
| D Space Bass | 0.06 | N 0.06 |
| A Velvet Grand | 0.06 | V 0.06 |
| C Stereo AnaStr II | 0.06 | P 0.06, F 0.06, N 0.03 |
| F Necklace Upright | 0.06 | V 0.06 |
| A White Grand | 0.06 | V 0.06 |
| D Amped Phase Clav | 0.06 | P 0.06, V 0.02 |
| D Mirror Image Pad | 0.06 | V 0.06 |
| D Big Analog Pluck | 0.06 | V 0.06 |
| C Supreme Soul Fp | 0.06 | V 0.06 |
| C Dance Lead | 0.05 | R 0.05, S 0.04, N 0.05, O 0.05 |
| E Calm Before Whl | 0.05 | V 0.03, F 0.05, N 0.04 |
| F 90s Organ | 0.05 | V 0.05, L 0.03 |
| D Grand Strings | 0.05 | P 0.05, V 0.05 |
| A Momentum Whl | 0.05 | V 0.03, F 0.05, O 0.05 |
| E Singing Upright | 0.05 | V 0.05 |
| D Calling Whl | 0.04 | V 0.04 |
| B Lush 12db Pad | 0.04 | V 0.04 |
| B Hi-Fi Grand | 0.04 | V 0.04 |
| B Gradient Whl | 0.04 | O 0.04 |
| F Circus Box | 0.04 | R 0.03, N 0.04 |
| E Fast Octaves | 0.04 | R 0.04 |
| E Turtle Lead | 0.04 | V 0.04 |
| D Soul Str Layer | 0.04 | R 0.04 |
| F Scream Lead AT | 0.04 | R 0.04 |
| E Snappy D6 | 0.04 | V 0.04 |
| F Slow Motion Pad | 0.03 | V 0.03, R 0.02 |
| A Texas Nights J3 | 0.03 | V 0.03 |
| D Fast Quintet | 0.03 | R 0.03 |
| A Silver Rush | 0.03 | V 0.03 |
| C OB Fanfare | 0.03 | V 0.03 |
| F ScissorSplit Whl | 0.03 | V 0.03 |
| A Hybrid Str Whl | 0.03 | R 0.03 |
| E Modern Descender | 0.03 | V 0.03 |
| F Analog Creature | 0.03 | O 0.03 |
| B Guitar Concerto | 0.03 | P 0.03, V 0.03 |
| A Bright Vibe Mk I | 0.03 | V 0.03 |
| A Silk Pad | 0.03 | R 0.02, N 0.03 |
| C Sweet Bells | 0.02 | V 0.02 |
| C Bounce Clav | 0.02 | V 0.02 |

## Method and limits

```bash
cargo run --release -p nord-tools --bin click_sweep -- <bank.ns4b> --skip 0 --limit 8   # 48 chunks of 8
```

The limits of the detector are in the [spec](../specs/click-detector.md): a jump smaller than the edges of a bright wave is missed, and a flat clipped top is not a jump. The `program` scenario keeps the first program's sounds.

## Implications

- The two cheapest fixes are the unsmoothed gains (V, L, C); they cover the most programs.
- The program change is the largest jump.

## Update 2026-12-26: cause V is smoothed

The master volume (row 2) now goes through the one-pole the firmware has on the CC7 gate words (`engine/volume_smooth.rs`, [master-stage-clamp](master-stage-clamp.md) s8). The `params` ratchet of `tests/click_stress.rs` drops from 8 to 4 findings; the `program` ratchet stays 2. The counts above were measured before; the factory bank was not re-swept.

## Follow-ups

- Fix V (done), L and C, then P, then R and S, lowering the CI ratchet each time.
- Listen to the N and O findings before treating them as defects.
