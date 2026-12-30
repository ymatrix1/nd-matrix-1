# Which panel edits the standalone plays, with and without the OS update file

- **Checked:** 2026-12-30
- **Sources (local, never committed):** OS v1.66 update `.zip` (`tools/nord_os_urls.py 1.66`), factory bank v1.66 (TWIN case only).
- **Question:** the owner reports that switching the TWIN amp on and off seems not to change the sound of the standalone 0.1.20 with the OS update file. Which panel controls do not change the audio?

## 1. TWIN

| Case | Result |
|---|---|
| Effects bay clicks (`AMP / EQ` on TWIN) into the engine of `standalone_engine`, Piano tab, with file | audible; the drive tables are loaded when `NS4_WAVE_TABLES` is set at start |
| Factory A:11 (the start-up program), Piano tab, whole mix, TWIN on against off | 2.5 to 5 kHz +13.0 dB with the file, +11.2 dB without |
| Same, **Syn A tab, which A:11 opens on** | at most 1.6 dB per band with the file (Org tab: 1.2 dB) |
| Same, **Syn C tab, the one on the owner's screenshot** | at most 0.6 dB per band with the file |
| Bay clicks, Syn C tab, TWIN (`twin_on_the_syn_c_tab_changes_synth_c_only`) | only chain 6 (Synth C) takes it; a piano note renders identically, a Synth C note changes |

The likely cause of the report, and the owner's own guess (not yet confirmed by them): the Effects tab was not the layer being listened to. The screenshot shows `Syn C`, TWIN lit, Drive 0 and Reverb Stage, with the OS v1.66 file loaded. The edits reach the right chain. A:11 has Synth C active, but it is a small part of that mix, so TWIN there is all but inaudible. The bay opens on the tab of the first active section (Synth, then Piano, then Organ; `panel/state.rs`) and follows a layer button, not the keys.

Two other causes that leave a chain without the tables or the change, not the report's on this evidence:

- A file chosen while the app runs is used after a restart (the panel says so). Without the tables the stand-in of D1371 plays, which is still a large change on the Piano.
- A program with a Morph depth on Drive kept the drive on with the unit switched off (fixed with this note, s2).

## 2. Fixed: knobs that did nothing after a program load

| Control | Condition | Before | After |
|---|---|---|---|
| Every FX knob with a Morph depth (Drive, Mid Freq, Mod Rate and Amount, Delay Mix, Feedback and Tempo, Reverb Mix) | program assigns Wheel / A.T. / pedal to it | identical renders | heard |
| Delay Tempo | any loaded program (its stored 14 bit time won) | identical renders | heard |
| Delay MST CLK division | any synced delay of a loaded program | stored division kept (by reading `fx/delay.rs`) | the new division |
| Synth Cutoff; Osc Ctrl of Pulse and FM | program assigns a Morph to it | identical renders | heard |

No render changes until a knob moves. The plugin's host parameters and CC1 (Mod 1 Amount) use the same setters.

## 3. Method

- Each row is one edit command the GUI sends (`FxEdit`, `OrganEdit`, `PianoEdit`, `SynthEdit`), applied by `apply_audio_command` to an engine from `standalone_engine` with the standalone's default firmware options, two values apart, on one layer. The chord C3 C4 G4 is held for about 1.4 s.
- Contexts: `fresh` (app start), `program` (after loading a default program), `morph` (the program has Wheel depths on the FX and synth knobs, Wheel at rest; FX and synth rows only).
- The number is the difference of the short time magnitude spectra in dB (0 = nothing in common, `=` = identical). **Heard** means at least -30 dB (**ASSUMED** floor, as PR #2030).
- **Limit: the table cannot be reproduced from the repository.** The harness was a temporary test and is not committed.
- Organ and Piano morphs (drawbars, levels) were not audited: the `morph` context has depths on FX and synth knobs only.
- Not covered: the widgets' own mapping to commands (only the Effects bay TWIN path was clicked), loaded piano or sample libraries (the pianos are the built in synthetic one), zones, split, pedals other than sustain, Extern, settings menus, master section.

## 4. Controls that are not heard

| Control | Why |
|---|---|
| Organ Pipe 1 against Pipe 2, without the file | the placeholder plays one wave for both (`organ/pipe2_wave.rs`) |
| Piano type | the edit only selects; the GUI then loads a `.npno`, which this run has none of |
| Piano TIMBRE Soft / Bright, Clav rocker 1 / 3, Soft Release, Pedal Noise | -35 to -38 dB on the synthetic piano; not measured with a real one |
| String Res | -84 to -94 dB: audible only with the opt-in firmware voices ([D2034](../decisions/D2034-string-res-voices-stay-opt-in.md), `ns4-wlko`) |
| Synth Sample timbre | no sample loaded |
| Synth OscEnv / FilterEnv Release | the decay envelope is near its end at key release |
| LFO to OSC CTRL on Super Saw | the native Super Saw does not read the LFO (`ns4-kn0b`); on Pulse it is heard |
| Legato against Mono | identical with this overlapping chord (not investigated) |
| Vibrato A.T. / Wheel | the controller is at rest (expected) |
| Arp Direction, Arp Gate in Up mode | the Arp mode carries the direction; Gate ENV is a Gate mode control |
| Gate ENV in Gate mode | no effect under the default firmware gate (`docs/specs/synth-engine.md`), the knob is still shown (`ns4-kn0b`) |

## 5. All rows

| Control | Without file (fresh / program / morph) | With file (fresh / program / morph) | Heard without / with |
|---|---|---|---|
| Mod1 A-Pan on/off | -12 / -12 / -12 | -12 / -12 / -12 | yes / yes |
| Mod1 A-Pan Rate | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Mod1 A-Pan Amount | -12 / -12 / -12 | -12 / -12 / -12 | yes / yes |
| Mod1 A-Pan Variation | -20 / -21 / -21 | -20 / -21 / -21 | yes / yes |
| Mod1 A-Pan MST CLK | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Mod1 Trem on/off | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod1 Trem Rate | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod1 Trem Amount | -5 / -5 / -6 | -5 / -5 / -6 | yes / yes |
| Mod1 Trem Variation | -14 / -14 / -15 | -14 / -14 / -15 | yes / yes |
| Mod1 Trem MST CLK | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod1 RM on/off | -2 / -2 / -3 | -2 / -2 / -3 | yes / yes |
| Mod1 RM Rate | -1 / -1 / -1 | -1 / -1 / -1 | yes / yes |
| Mod1 RM Amount | -1 / -2 / -3 | -1 / -2 / -3 | yes / yes |
| Mod1 RM Variation | -13 / -16 / -12 | -13 / -16 / -12 | yes / yes |
| Mod1 A-Wah on/off | -3 / -2 / -3 | -3 / -2 / -3 | yes / yes |
| Mod1 A-Wah Rate | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Mod1 A-Wah Amount | -3 / -2 / -2 | -3 / -2 / -2 | yes / yes |
| Mod1 A-Wah Variation | -3 / -2 / -3 | -3 / -2 / -3 | yes / yes |
| Mod1 Wah on/off | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Mod1 Wah Rate | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Mod1 Wah Amount | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Mod1 Wah Ped | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| Mod1 Wah Ped pos | -1 / -1 / -1 | -1 / -1 / -1 | yes / yes |
| Mod1 Wah MST CLK | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Mod1 Pump on/off | -9 / -9 / -8 | -9 / -9 / -8 | yes / yes |
| Mod1 Pump Rate | -9 / -9 / -9 | -9 / -9 / -9 | yes / yes |
| Mod1 Pump Amount | -8 / -9 / -8 | -8 / -9 / -8 | yes / yes |
| Mod1 Pump Ped | -10 / -10 / -9 | -10 / -10 / -9 | yes / yes |
| Mod1 Pump Ped pos | -13 / -15 / -14 | -13 / -15 / -14 | yes / yes |
| Mod1 Pump MST CLK | -12 / -9 / -9 | -12 / -9 / -9 | yes / yes |
| Mod2 Phaser on/off | -12 / -10 / -10 | -12 / -10 / -10 | yes / yes |
| Mod2 Phaser Rate | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Mod2 Phaser Amount | -12 / -10 / -10 | -12 / -10 / -10 | yes / yes |
| Mod2 Phaser Variation | -20 / -20 / -20 | -20 / -20 / -20 | yes / yes |
| Mod2 Flanger on/off | -6 / -5 / -5 | -6 / -5 / -5 | yes / yes |
| Mod2 Flanger Rate | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod2 Flanger Amount | -6 / -5 / -5 | -6 / -5 / -5 | yes / yes |
| Mod2 Flanger Variation | -9 / -8 / -8 | -9 / -8 / -8 | yes / yes |
| Mod2 Chorus on/off | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Mod2 Chorus Rate | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod2 Chorus Amount | -6 / -7 / -7 | -6 / -7 / -7 | yes / yes |
| Mod2 Chorus Variation | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Mod2 Ensemble on/off | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod2 Ensemble Rate | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Mod2 Ensemble Amount | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Mod2 Ensemble Variation | -12 / -13 / -13 | -12 / -13 / -13 | yes / yes |
| Mod2 Vibe on/off | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Mod2 Vibe Rate | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Mod2 Vibe Amount | -8 / -6 / -6 | -8 / -6 / -6 | yes / yes |
| Mod2 Vibe Variation | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Mod2 Spin on/off | -19 / -19 / -19 | -19 / -19 / -19 | yes / yes |
| Mod2 Spin Rate | -17 / -17 / -17 | -17 / -17 / -17 | yes / yes |
| Mod2 Spin Amount | -19 / -19 / -19 | -19 / -19 / -19 | yes / yes |
| Mod2 Spin Variation | -15 / -15 / -15 | -15 / -15 / -15 | yes / yes |
| Amp SMALL on/off (drive 0) | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Amp JC on/off (drive 0) | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Amp TWIN on/off (drive 0) | -11 / -11 / -11 | -12 / -12 / -12 | yes / yes |
| Amp LP24 on/off (drive 0) | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Amp HP24 on/off (drive 0) | -1 / -1 / -2 | -1 / -1 / -2 | yes / yes |
| Amp TO ROTARY on/off | -10 / -17 / -17 | -10 / -17 / -17 | yes / yes |
| Amp SMALL Variation | -9 / -9 / -9 | -8 / -8 / -8 | yes / yes |
| Drive SMALL | -4 / -4 / -4 | -3 / -3 / -3 | yes / yes |
| Amp JC Variation | -6 / -6 / -6 | -7 / -7 / -7 | yes / yes |
| Drive JC | -3 / -3 / -3 | -4 / -4 / -4 | yes / yes |
| Amp TWIN Variation | -19 / -19 / -19 | -14 / -14 / -14 | yes / yes |
| Drive TWIN | -3 / -3 / -3 | -4 / -4 / -4 | yes / yes |
| Drive (EQ only) | -6 / -6 / -6 | -4 / -4 / -4 | yes / yes |
| EQ Low | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| EQ Mid | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| EQ Mid Freq | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| EQ High | -17 / -17 / -17 | -17 / -17 / -17 | yes / yes |
| LP24 Freq | -0 / -0 / -0 | -0 / -0 / -0 | yes / yes |
| LP24 Res | -1 / -1 / -1 | -1 / -1 / -1 | yes / yes |
| Comp on/off | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Comp Amount | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Comp Fast | -17 / -17 / -17 | -17 / -17 / -17 | yes / yes |
| Delay on/off | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Delay Tempo (time) | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Delay Feedback | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Delay Mix | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Delay MST CLK | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Delay filter LP | -19 / -19 / -19 | -19 / -19 / -19 | yes / yes |
| Delay filter HP | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Delay filter BP | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Delay fx ENS | -19 / -20 / -20 | -19 / -20 / -20 | yes / yes |
| Delay fx ENS Variation | -15 / -15 / -15 | -15 / -15 / -15 | yes / yes |
| Delay fx VIBE | -16 / -16 / -16 | -16 / -16 / -16 | yes / yes |
| Delay fx VIBE Variation | -15 / -15 / -15 | -15 / -15 / -15 | yes / yes |
| Delay fx CHOR | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Delay fx CHOR Variation | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Delay fx FLAM | -13 / -12 / -12 | -13 / -12 / -12 | yes / yes |
| Delay fx FLAM Variation | -13 / -13 / -13 | -13 / -13 / -13 | yes / yes |
| Delay fx SPACE | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Delay fx SPACE Variation | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Delay Analog | -19 / -8 / -9 | -19 / -8 / -9 | yes / yes |
| Delay Ping Pong | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Reverb Spring on/off | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Reverb Spring Mix | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Reverb Spring Bright | -18 / -18 / -18 | -18 / -18 / -18 | yes / yes |
| Reverb Spring Dark | -21 / -21 / -21 | -21 / -21 / -21 | yes / yes |
| Reverb Spring Var/Chorale | -11 / -11 / -11 | -11 / -11 / -11 | yes / yes |
| Reverb Booth on/off | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Reverb Booth Mix | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Reverb Booth Bright | -17 / -17 / -17 | -17 / -17 / -17 | yes / yes |
| Reverb Booth Dark | -14 / -14 / -14 | -14 / -14 / -14 | yes / yes |
| Reverb Booth Var/Chorale | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Reverb Room on/off | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Reverb Room Mix | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Reverb Room Bright | -20 / -20 / -20 | -20 / -20 / -20 | yes / yes |
| Reverb Room Dark | -15 / -15 / -15 | -15 / -15 / -15 | yes / yes |
| Reverb Room Var/Chorale | -9 / -9 / -9 | -9 / -9 / -9 | yes / yes |
| Reverb Stage on/off | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Reverb Stage Mix | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Reverb Stage Bright | -18 / -18 / -18 | -18 / -18 / -18 | yes / yes |
| Reverb Stage Dark | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Reverb Stage Var/Chorale | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Reverb Hall on/off | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Reverb Hall Mix | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Reverb Hall Bright | -23 / -23 / -23 | -23 / -23 / -23 | yes / yes |
| Reverb Hall Dark | -18 / -18 / -18 | -18 / -18 / -18 | yes / yes |
| Reverb Hall Var/Chorale | -9 / -9 / -9 | -9 / -9 / -9 | yes / yes |
| Reverb Cathedral on/off | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Reverb Cathedral Mix | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Reverb Cathedral Bright | -29 / -29 / -29 | -29 / -29 / -29 | yes / yes |
| Reverb Cathedral Dark | -18 / -18 / -18 | -18 / -18 / -18 | yes / yes |
| Reverb Cathedral Var/Chorale | -10 / -10 / -10 | -10 / -10 / -10 | yes / yes |
| Rack FX on/off | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Organ drawbar 1 | -6 / -6 | -6 / -6 | yes / yes |
| Organ drawbar 2 | -8 / -8 | -8 / -8 | yes / yes |
| Organ drawbar 3 | -8 / -8 | -8 / -8 | yes / yes |
| Organ drawbar 4 | -10 / -10 | -10 / -10 | yes / yes |
| Organ drawbar 5 | -12 / -12 | -9 / -9 | yes / yes |
| Organ drawbar 6 | -12 / -12 | -10 / -10 | yes / yes |
| Organ drawbar 7 | -19 / -19 | -16 / -16 | yes / yes |
| Organ drawbar 8 | -15 / -15 | -14 / -14 | yes / yes |
| Organ drawbar 9 | -17 / -16 | -14 / -14 | yes / yes |
| Organ model Vox (vs B3) | -4 / -3 | -4 / -3 | yes / yes |
| Organ model Farfisa (vs B3) | -3 / -4 | -3 / -4 | yes / yes |
| Organ model Pipe 1 (vs B3) | -13 / -13 | -12 / -13 | yes / yes |
| Organ model Pipe 2 (vs B3) | -13 / -13 | -9 / -7 | yes / yes |
| Organ model B3 Bass (vs B3) | -4 / -3 | -4 / -4 | yes / yes |
| Organ model Pipe1 vs Pipe2 | = / = | -10 / -10 | no / yes |
| Percussion on/off | -10 / -10 | -9 / -9 | yes / yes |
| Percussion Soft | -11 / -11 | -10 / -10 | yes / yes |
| Percussion Fast | -22 / -22 | -12 / -12 | yes / yes |
| Percussion Third | -17 / -17 | -6 / -6 | yes / yes |
| Percussion Poly | -17 / -17 | -7 / -6 | yes / yes |
| Organ Octave | -4 / -4 | -3 / -4 | yes / yes |
| Vib/Chorus V1 | -19 / -19 | -14 / -14 | yes / yes |
| Vib/Chorus C1 | -16 / -16 | -13 / -13 | yes / yes |
| Vib/Chorus V3 | -10 / -10 | -13 / -13 | yes / yes |
| Vib/Chorus C3 | -8 / -8 | -14 / -13 | yes / yes |
| Vib/Chorus on Vox | -19 / -19 | -18 / -18 | yes / yes |
| Vib/Chorus on Farfisa | -8 / -8 | -8 / -8 | yes / yes |
| Vib/Chorus on Pipe1 | -8 / -8 | -8 / -8 | yes / yes |
| Rotary on/off (organ) | -9 / -17 | -9 / -17 | yes / yes |
| Rotary slow/fast | -16 / -16 | -16 / -16 | yes / yes |
| Rotary Stop mode | -18 / -18 | -18 / -18 | yes / yes |
| Rotary Close Mic | -26 / -28 | -27 / -28 | yes / yes |
| Rotary Angle | -19 / -19 | -19 / -19 | yes / yes |
| Rotary Stop angle | -20 / -20 | -20 / -20 | yes / yes |
| Rotary Drive | -3 / -3 | -3 / -3 | yes / yes |
| Drawbar Live | -1 / -1 | -1 / -1 | yes / yes |
| Piano type Grand vs Electric | = / = | = / = | no / no |
| Piano type Grand vs Upright | = / = | = / = | no / no |
| Timbre Soft (Grand) | -35 / -35 | -35 / -35 | below floor / below floor |
| Timbre Soft (Electric) | -28 / -28 | -28 / -28 | yes / yes |
| Timbre Mid (Grand) | -18 / -18 | -18 / -18 | yes / yes |
| Timbre Mid (Electric) | -23 / -23 | -23 / -23 | yes / yes |
| Timbre Bright (Grand) | -36 / -36 | -36 / -36 | below floor / below floor |
| Timbre Bright (Electric) | -22 / -22 | -22 / -22 | yes / yes |
| Timbre Dyno1 (Grand) | -18 / -18 | -18 / -18 | yes / yes |
| Timbre Dyno1 (Electric) | -18 / -18 | -18 / -18 | yes / yes |
| Timbre Dyno2 (Grand) | -16 / -16 | -16 / -16 | yes / yes |
| Timbre Dyno2 (Electric) | -16 / -16 | -16 / -16 | yes / yes |
| Clav rocker 1 | -35 / -35 | -35 / -35 | below floor / below floor |
| Clav rocker 2 | -18 / -18 | -18 / -18 | yes / yes |
| Clav rocker 3 | -36 / -36 | -36 / -36 | below floor / below floor |
| KB Touch Light | -16 / -16 | -16 / -16 | yes / yes |
| KB Touch Heavy | -16 / -16 | -16 / -16 | yes / yes |
| String Res | -94 / -94 | -94 / -94 | below floor / below floor |
| Pedal Noise | = / = | = / = | no / no |
| Soft Release | -38 / -38 | -38 / -38 | below floor / below floor |
| Unison 1 | -16 / -16 | -16 / -16 | yes / yes |
| Dyn Comp 1 | -22 / -22 | -22 / -22 | yes / yes |
| Unison 2 | -11 / -11 | -11 / -11 | yes / yes |
| Dyn Comp 2 | -18 / -18 | -18 / -18 | yes / yes |
| Unison 3 | -9 / -9 | -9 / -9 | yes / yes |
| Dyn Comp 3 | -15 / -15 | -15 / -15 | yes / yes |
| Piano Octave | -2 / -2 | -2 / -2 | yes / yes |
| Piano Level | -1 / -1 | -1 / -1 | yes / yes |
| Synth Osc Mode Wave | -2 / -1 / -1 | -4 / -1 / -1 | yes / yes |
| Synth Osc Mode FM | -1 / -0 / -0 | -1 / -0 / -0 | yes / yes |
| Synth Waveform | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Synth OscCtrl Super Saw | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Synth OscCtrl Pulse | -2 / -1 / -1 | -2 / -1 / -1 | yes / yes |
| Synth OscCtrl FM | -2 / -3 / -3 | -2 / -3 / -3 | yes / yes |
| Synth Wavetable index | -6 / -7 / -7 | -2 / -3 / -3 | yes / yes |
| Synth FM ratio | -3 / -4 / -4 | -3 / -4 / -4 | yes / yes |
| Synth FM wave | -3 / -2 / -2 | -3 / -2 / -2 | yes / yes |
| Synth FM sub amount | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| Synth Sample timbre (no sample) | silent / silent / silent | silent / silent / silent | no (needs a sample) / no (needs a sample) |
| Synth Pitch | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| Synth Octave | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Synth Detune | -4 / -3 / -3 | -4 / -3 / -3 | yes / yes |
| Synth OscEnv Amount (pitch) | -4 / -5 / -5 | -4 / -5 / -5 | yes / yes |
| Synth OscEnv Attack | -1 / -1 / -1 | -1 / -1 / -1 | yes / yes |
| Synth OscEnv Decay | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| Synth OscEnv Release | -78 / -68 / -68 | -78 / -68 / -68 | below floor / below floor |
| Synth OscEnv Velocity | -5 / -8 / -8 | -5 / -8 / -8 | yes / yes |
| Synth OscEnv to pitch | -4 / -5 / -5 | -4 / -5 / -5 | yes / yes |
| Synth Filter type HP | -1 / -1 / -1 | -1 / -1 / -1 | yes / yes |
| Synth Filter type Transistor | -4 / -9 / -9 | -6 / -18 / -18 | yes / yes |
| Synth Filter on/off | -4 / -1 / -1 | -4 / -1 / -1 | yes / yes |
| Synth Filter LP+HP | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Synth Cutoff | -3 / -0 / -0 | -3 / -0 / -0 | yes / yes |
| Synth Resonance | -1 / -1 / -1 | -1 / -1 / -1 | yes / yes |
| Synth KB Track | -6 / -3 / -3 | -6 / -3 / -3 | yes / yes |
| Synth Filter Drive (ladder) | -9 / -9 / -9 | -9 / -9 / -9 | yes / yes |
| Synth Filter Drive (LP24) | -6 / -7 / -7 | -6 / -7 / -7 | yes / yes |
| Synth FilterEnv Amount | -10 / -2 / -2 | -10 / -2 / -2 | yes / yes |
| Synth FilterEnv Attack | -4 / -1 / -1 | -4 / -1 / -1 | yes / yes |
| Synth FilterEnv Decay | -4 / -1 / -1 | -4 / -1 / -1 | yes / yes |
| Synth FilterEnv Release | -143 / -150 / -150 | -143 / -150 / -150 | below floor / below floor |
| Synth FilterEnv Velocity | -16 / -8 / -8 | -16 / -8 / -8 | yes / yes |
| Synth Amp Attack | -8 / -8 / -8 | -8 / -8 / -8 | yes / yes |
| Synth Amp Decay | -14 / -0 / -0 | -14 / -0 / -0 | yes / yes |
| Synth Amp Release | -8 / -10 / -10 | -8 / -10 / -10 | yes / yes |
| Synth Amp Velocity | -11 / -11 / -11 | -11 / -11 / -11 | yes / yes |
| Synth LFO Amount -> pitch | -2 / -2 / -3 | -2 / -2 / -3 | yes / yes |
| Synth LFO Amount -> cutoff | -10 / -5 / -5 | -10 / -5 / -5 | yes / yes |
| Synth LFO Amount -> osc ctrl | = / = / = | = / = / = | no / no |
| Synth LFO Rate | -10 / -7 / -7 | -10 / -7 / -7 | yes / yes |
| Synth LFO Shape | -10 / -7 / -7 | -10 / -7 / -7 | yes / yes |
| Synth LFO Clock Sync | -10 / -7 / -8 | -10 / -7 / -8 | yes / yes |
| Synth LFO Division | -10 / -7 / -7 | -10 / -7 / -7 | yes / yes |
| Synth Voice Mono | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| Synth Voice Legato vs Mono | = / = / = | = / = / = | no / no |
| Synth Note Priority | -2 / -2 / -2 | -2 / -2 / -2 | yes / yes |
| Synth Glide | -4 / -4 / -4 | -4 / -4 / -4 | yes / yes |
| Synth Unison | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Synth Vibrato Delay (controller at 0) | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Synth Vibrato AT (controller at 0) | = / = / = | = / = / = | no / no |
| Synth Vibrato Wheel (controller at 0) | = / = / = | = / = / = | no / no |
| Synth Vibrato Rate | -4 / -6 / -6 | -4 / -6 / -6 | yes / yes |
| Synth Vibrato Depth | -4 / -5 / -5 | -4 / -5 / -5 | yes / yes |
| Synth Vibrato Delay | -6 / -6 / -6 | -6 / -6 / -6 | yes / yes |
| Synth Arp on/off | -2 / -3 / -3 | -2 / -3 / -3 | yes / yes |
| Synth Arp Direction | = / = / = | = / = / = | no / no |
| Synth Arp Mode Down | -4 / -3 / -3 | -4 / -3 / -3 | yes / yes |
| Synth Arp Range | -6 / -4 / -4 | -6 / -4 / -4 | yes / yes |
| Synth Arp Rate | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Synth Arp Gate | = / = / = | = / = / = | no / no |
| Synth Arp Clock Sync | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Synth Arp Division | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Synth Pattern on/off | -3 / -3 / -3 | -3 / -3 / -3 | yes / yes |
| Synth Pattern preset | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Synth KB Hold | -5 / -5 / -5 | -5 / -5 / -5 | yes / yes |
| Synth Gate mode on/off | -7 / -7 / -7 | -7 / -7 / -7 | yes / yes |
| Synth Gate ENV (Gate mode) | = / = / = | = / = / = | no / no |
| Synth LFO Amount -> osc ctrl (Pulse) | -6 / -4 / -4 | -6 / -4 / -4 | yes / yes |
| Synth Sustped | -3 / -6 / -6 | -3 / -6 / -6 | yes / yes |
| Piano Sustped | -24 / -24 | -24 / -24 | yes / yes |
| Organ Sustped | -5 / -5 | -5 / -5 | yes / yes |
| String Res (pedal) | -84 / -84 | -84 / -84 | below floor / below floor |
| Pedal Noise (pedal) | -36 / -36 | -36 / -36 | below floor / below floor |

## Implications

- The tab names a layer but not whether it is heard. UX proposals, none implemented (`ns4-kn0b`): dim the tab label and add `off` when its layer is not in the scene or its fader is at 0; a signal light on the tab, lit while its chain puts out sound (this also covers a layer that sounds, but quietly); flash the layer's card while an effect knob of its tab moves.

- A knob that a program can Morph or store as a raw firmware word needs a setter that moves that source too (`fx/knob_edit.rs`, `engine/knob_edit.rs`).

## Follow-ups

`ns4-kn0b`, `ns4-wlko`, `ns4-cc59`.
