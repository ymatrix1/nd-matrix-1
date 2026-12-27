# Manual audit: Nord Stage 4 User Manual v1.6X against `main`

- **Checked:** 2026-12-27
- **Sources:** Nord Stage 4 User Manual OS v1.6x, Edition N (76 pages), from the vendor site into the git-ignored `.reference/manual-v16x/`; printed page numbers. Code: `main` plus PR #1830 (Store). Earlier audio-only cross-check: [manual-v16x-crosscheck](manual-v16x-crosscheck.md).
- **Question:** which behaviours the manual describes are missing or incomplete?

## Method

Four readers each took a page range and wrote one row per behaviour, then checked it in the code. A second reader then read each half again without the rows first: it added 17 behaviours and corrected 12 statuses. Nothing was built or run for the audit, so `tested` means a test exists, not that it passed or covers the whole behaviour. The second reading found 8 overstated `tested` rows without auditing all of them.

Statuses: tested, untested (implemented, no test found), partial, missing, hardware (physical, outside an emulator). The full row list with evidence is `docs/manual-features.tsv` (separate PR).

## Result

| Chapter | Pages | tested | untested | partial | missing | hardware |
|---|---|---|---|---|---|---|
| 1. Introduction | 2-8 | 7 | 1 | 9 | 1 | 3 |
| 2. Overview | 9-10 | 17 | 4 | 16 | 0 | 0 |
| 3. Getting started | 11-18 | 56 | 32 | 79 | 5 | 3 |
| 4. Organ | 19-22 | 38 | 2 | 23 | 2 | 0 |
| 5. Piano | 23-26 | 50 | 15 | 33 | 3 | 2 |
| 6. Synth | 27-37 | 74 | 12 | 176 | 4 | 2 |
| 7. Program | 38-45 | 66 | 20 | 104 | 34 | 6 |
| 8. Extern | 46-47 | 2 | 1 | 23 | 1 | 1 |
| 9. Effects | 48-53 | 87 | 17 | 33 | 6 | 1 |
| 10. MIDI | 54-56 | 24 | 2 | 33 | 10 | 0 |
| 11. Menus | 57-64 | 49 | 3 | 55 | 10 | 4 |
| Appendices | 65-76 | 16 | 0 | 5 | 53 | 11 |
| **All** | | 486 | 109 | 589 | 129 | 33 |

## Largest gaps

Many gaps are in the app's screen rather than the engine: the engine has the behaviour and nothing on screen reaches it.

| Gap | Pages |
|---|---|
| Morphs cannot be assigned in the app | 15, 38-39 |
| Synth: no waveform type / category / wave selectors, no OSC CTRL, filter envelope, Glide, Mono / Legato, Unison, arpeggiator rate / mode / pattern, Vibrato menu | 16-17, 27-37 |
| No Keyboard Split page (points, SET KEY, crossfade) | 14-15, 39 |
| Store has no bank location or Live target, ignores Memory Protect, cannot store presets | 13, 40-44, 57 |
| LIVE mode, program buttons, page / bank, Num Pad, Organize disabled or absent | 13, 44-45 |
| Effects: several layer controls missing on screen (PR #1813 adds some) | 17-18, 48-53 |
| Extern cannot be enabled on screen; no CC or program dials | 46-47, 63 |
| No MIDI output is sent (PR #1831 covers the plugin) | 54-56, 66 |
| Most Appendix II CC / NRPN parameters are not received | 68-69 |
| Aux KB, Extern and output-bus settings are not stored per program | 44, 55, 57, 59 |

## By chapter

Every `partial` and `missing` row, in page order.

### 1. Introduction (p.2-8)

**Missing (1)**

- p.3 Sample Editor: create custom sample instruments (drag and drop audio, auto mapping, pitch detection, looping, transfer): No sample editor

**Partial (9)**

- p.3 Nord Piano and Sample Library sounds can be loaded to replace instrument sounds: The app loads .npno/.nsmp4/.ns4b files for playing; it does not replace sounds inside an instrument image from the UI
- p.3 Sound Manager: backup, transfer and organise sounds: Separate nord-manager crate, not part of the app UI; PR #1811 adds sound memory/folder view
- p.7 Physical drawbars with LED graphs: On-screen drawbars with a number; no LED ladder (PR #1820)
- p.7 Dedicated OLED display for the Synth section: A response scope and tabs stand in; no OLED pages or three display dials
- p.7 Own effects per Piano and Synth layer, one shared set for both Organ layers: Engine has six chains; app UI cannot address Synth B or C chains on their own (PR #1813)
- p.7 Seamless transitions: sustaining notes continue through a program change: Voices are not reset, but a sounding voice can lose its sound bank on the change (PR #1826)
- p.7 Extern mode in the Synth section controls external MIDI instruments: Engine sends Extern output; the Synth bay has no Extern mode (only Settings menu items)
- p.7 Morph: several parameters changed from one physical controller: Engine applies morphs from programs; no assign gesture in the app UI (plugin has depth host parameters for levels and cutoff only)
- p.8 Factory programs, presets, samples and pianos can be restored from backup files: App opens a .ns4b backup for playing; there is no restore-to-factory action

### 2. Overview (p.9-10)

**Partial (16)**

- p.9 B3 energy robbing gives a gentle compression: Default drawbar sum is linear; the firmware soft clip exists only in the opt-in B3 / Bass processor stages
- p.9 Six piano types: Grand, Upright, Electric, Clav/Harpsichord, Digital, Misc: All six selectable; sixth is labelled Layer; only a render test covers the chips
- p.10 Piano and Clav Timbre quick tone settings: Piano timbres and Clav rockers in UI; Clav combinations have no verified engine EQ (cross-check D1)
- p.10 Program section: navigate, store, performance features, settings menus, preset banks: Browser, steppers, Save and Settings exist; Live, bank/location Store and Organize are absent
- p.10 Super Wave category of multi-oscillator sounds: No category/waveform selector in the app UI
- p.10 FM, digital Waves and analog waveforms with single or dual oscillators and waveshaping: Only oscillator mode chips; no waveform, wave or algorithm selection
- p.10 Display shows waveform or sample selection and filter/envelope settings: One title line; no waveform/sample dials
- p.10 Combined low-pass/high-pass filter: Opt-in firmware stage only; FilterModel and app UI lack LP+HP
- p.10 Arpeggiator with Poly, Gate and Pattern modes across layers: Engine has all; app UI has no Poly or Gate mode selector
- p.10 Dedicated Amp, Filter and Oscillator envelopes: UI has Amp and Osc (Mod) envelope; no filter envelope controls
- p.10 LFO and unison control: LFO present; no synth Unison control in the app UI
- p.10 Each effect has a Variation setting: No Variation control for Mod 1, Mod 2 or Amp in the app UI (PR #1813)
- p.10 Delay with Analog mode, feedback effects with Variations and filters: Analog and Ping Pong only; feedback effects, variation and filter have no control (PR #1813)
- p.10 Amp simulations with Variations, EQ and resonant filters: EQ and Drive only; no amp model, variation or filter list (PR #1813)
- p.10 Reverb rooms from Booth to Cathedral plus Spring, with Variations and Chorale, per layer: Rooms, Bright/Dark, Chorale present; Synth B/C not individually reachable
- p.10 Many effect parameters can be morphed by wheel, pedal or aftertouch: Engine only; app UI cannot assign

### 3. Getting started (p.11-18)

**Missing (5)**

- p.11 Hold MONITOR and turn a knob to view the stored value without changing it: No Monitor function
- p.15 SOLO button in the Program area monitors one layer (focused by its layer button): Only whole-section solo chips; no layer monitor
- p.15 Solo is left by pressing SOLO again or Shift/Exit: No layer solo
- p.16 Waveform and sample selection shows the item's position and the count within its category: No index/count readout found; the Synth bay title prints only mode and waveform name.
- p.17 Top row of the Arp menu shows the current waveform or sample: Arp tab has no sound line of its own

**Partial (79)**

- p.11 512 programs in 8 banks A-H of 64: Banks can be browsed; the app cannot store into bank locations
- p.11 Eight Program buttons select programs: No 1-8 program buttons in the app UI
- p.11 PAGE 3/4 buttons step program pages of 8 (8 pages per bank): No page navigation in the app UI
- p.11 Dials without end stops step through parameters: No encoders; chips, selects and drag values
- p.11 Green Morph LED on each knob lights when a morph targets that parameter: Ring highlights all morphable knobs while a source is selected, not the assigned ones
- p.12 Repeated presses of a selector cycle through options: App uses direct chips and dropdowns; cycle helper not wired
- p.12 Synth function buttons (red frame) open settings on the Synth display with three dials: Sub-tabs instead of function buttons and display dials
- p.12 Holding Shift gives a control its secondary function: No Shift in the app UI; logic only in nord-panel
- p.12 Press-and-hold a button gives its Shift function: Gesture model tested in nord-panel but not used by the app UI
- p.12 Hold a down-arrow button (e.g. Master Clock) to access extra settings: No hold gestures in the app UI
- p.12 Double tap latches Section Edit and Morph Assign; press again or Exit leaves: Morph pills toggle on click; Section Edit absent; Escape does not clear the morph latch
- p.12 List view for the Waveform dial: Samples are listed; no oscillator waveform list
- p.12 PROG VIEW button cycles three display modes: Model only; no control or display in the app UI
- p.12 View 1: bank, number, name, with parameter hints in the lower half: Top bar shows id and name; no parameter hints
- p.12 View 2: adds focused layer sound of each section: Only per-bay sound fields; no selectable view
- p.12 View 3: all layers with program name small at top: No such view in the app UI
- p.12 Turning the Piano Select dial browses piano sounds: No dial in the app UI; sounds are picked in the browser
- p.12 TYPE button switches piano type and the six-way indicator follows: Type chips exist; effect on picking a sound of that type not tested
- p.13 Editing marks the program with E next to its number: Shows an asterisk before the name; several controls (e.g. Poly, Close mic, Preset/Live) do not set it
- p.13 Memory is protected from the factory; storing is blocked until turned off: Setting exists but nothing checks it on Save
- p.13 STORE starts storing; the Store LED flashes and the display asks for a location: Save modal asks name, bank label, category; no flashing LED or location
- p.13 Some programs are named after a piano; the name does not follow a piano change: Name is stored text; no test of this rule
- p.13 Press STORE again to overwrite the current location: Overwrite exists only for app user presets, not bank locations
- p.13 Pick another destination with the dial and Page buttons: No destination location picker in the app UI
- p.13 Destination program becomes audible so it can be auditioned before being replaced: No audition during Store in the app UI
- p.13 Eight Live programs store every edit instantly: LIVE chip is disabled in the app UI
- p.13 LIVE MODE button then Program buttons navigate the Live programs: No Live control in the app UI
- p.13 Switching Live programs keeps the edits of the one left: Not reachable in the app UI
- p.13 A Live program can be stored into a program bank with Store: Not reachable in the app UI
- p.13 A program can be stored into a Live location, replacing it: Not reachable in the app UI
- p.13 Press LIVE MODE again to return to the program banks: Not reachable in the app UI
- p.13 Shipped Live programs are copies of the first eight programs of bank A: Live slots come from the backup; no default copy of bank A; unreachable in the app UI
- p.14 FX Focus follows the layer button pressed in Organ, Piano or Synth: Layer buttons do not move FX focus; only the section FX chips do
- p.14 Current effect focus shown by FX FOCUS LED by each section ON button and in the FX area: Tab and FX chip highlight; no per-layer indication
- p.14 Delay controls: rate, feedback, filter, effects, dry/wet: Only feedback and dry/wet; no tempo, filter or effect controls (PR #1813)
- p.14 Preset Library SYNTH button turns the section on and opens preset browsing: Sound field opens the browser; turning the section on by opening it does not happen (only the preset layer flags apply)
- p.14 Shift + Preset Library button opens Single Layer load for one layer: Engine and library support it; the app browser always loads the whole section
- p.14 Single Layer load keeps the other layers of the section intact: Not reachable from the app browser
- p.15 Fresh split is a single Mid point at C4: Default is ASSUMED and no test asserts it through the chip
- p.15 Hold SPLIT ON/SET to edit split point positions: No split screen in the app UI although the chip tooltip mentions one
- p.15 Each split point has a Note and an xFade row chosen with Program button 1: Engine edit only; no app control
- p.15 Low and High split points can be set Off: No app control
- p.15 Green LED above the keyboard marks the split point: Zone rail shows four equal blocks, not the split keys
- p.15 LMH LEDs above SPLIT show split on and which points are active: Chip text shows point note names instead
- p.15 Double-tap Section Edit to set KB Zone for all Synth layers at once: No Section Edit in the app UI
- p.15 Hold a Morph Assign button and move a destination to set the range: Pills only highlight; moving a control creates no morph; engine edit and plugin host parameters cover levels and cutoff only
- p.15 Morph Piano B level from the wheel with its fader: Plays when in a program; cannot be assigned in the app UI
- p.15 One source can control several parameters: Engine only; no assignment in app UI
- p.15 One source can raise one value while lowering another (crossfade): Engine only; no assignment in app UI
- p.16 Press down a layer button briefly to turn a synth layer off: Power button click, no hold
- p.16 Sound Init (Shift+Waveform) resets the synth layer to defaults: Edit not wired to any app control; Init chip does Layer Init instead
- p.16 MODE selector chooses Analog or Samples: Analog, Wavetable, FM, Sample chips; no Extern
- p.16 Three display dials set TYPE, CAT and WAVE (e.g. Analog, Pure, Sawtooth): No waveform type/category/wave control in the app UI
- p.16 OSC CTRL has no effect on a single (Pure) oscillator: No Osc Ctrl knob in the app UI; no-effect rule for Pure not asserted
- p.16 Multi category provides multi-saw waves (e.g. two saws an octave apart): Not selectable in the app UI
- p.16 OSC CTRL sets detune for Multi waves and the display shows the value: A separate Detune knob; no Osc Ctrl control
- p.16 Filter ON button: No Filter ON control in the app UI
- p.16 Filter ENV AMT sets envelope depth on the filter: Knob shown is Osc Env; no filter Env Amt
- p.16 Filter TYPE button and TYPE dial step through filter types: Five chips; LP+HP absent
- p.16 AMP ENVELOPE button opens amp envelope controls: Env & LFO sub-tab
- p.16 Hold WAVEFORM while turning SAMPLE to change sample without reapplying preset settings: Library flag only; no app control
- p.17 RATE knob sets arpeggio speed: No arp Rate control in the app UI
- p.17 Direction Up (default, low to high then repeat): No direction control in the app UI
- p.17 Direction Down, Up/Down and Random: No direction control in the app UI
- p.17 Zig Zag: two steps forward, one back: No control in the app UI
- p.17 Pattern settings act only when Pattern mode is enabled (Shift+Arp/Gate Mode): No Pattern on/off control; editing a preset turns it on
- p.17 RANGE/ENV sets range up to 4 octaves in thirds of an octave: UI offers only 1-4 whole octaves
- p.17 POLY mode plays chord inversions repeatedly: No mode selector in the app UI
- p.17 GATE mode switches the sound on and off rhythmically: No mode selector or envelope hardness knob in the app UI
- p.17 Shift + Arp RATE locks the arpeggio to Master Clock; MST CLK LED lights: Mst Clk chip in Arp tab; no rate control to choose subdivision
- p.17 RATE selects note subdivision shown on the display (1/4, 1/8, triplets with T): No subdivision control or readout in the app UI
- p.17 Delay TEMPO can be set by hand to fit the arpeggio: No Delay tempo control in the app UI (PR #1813)
- p.17 Shift + Delay TEMPO slaves the delay to Master Clock: No control in the app UI (PR #1813)
- p.17 With sync on, the TEMPO knob picks the division (e.g. 1/16) shown on the display: No control or readout in the app UI (PR #1813)
- p.17 Arp, synth LFO, Delay and Mod 1 rate can all sync to Master Clock: Arp and LFO toggles only; Delay and Mod 1 sync have no control (PR #1813)
- p.17 One clock serves all synth layers and the Organ and Piano effects: Arp restart on master sync pending in PR #1817; effect sync not controllable in UI
- p.18 Morphable level fader per organ layer: Morph plays from programs; cannot be assigned in the app UI
- p.18 With both layers on, the focused layer LED blinks: Focused letter is lit steadily; no blink
- p.18 Pressing a layer button focuses Organ effects and lights FX FOCUS: Layer button does not change FX focus

### 4. Organ (p.19-22)

**Missing (2)**

- p.19 Drawbars are morph destinations in Preset mode: Engine has no drawbar morph (stored deltas are decoded only)
- p.20 LEDs 5-8 lit for an active voice, LEDs 1-4 for an inactive one: No drawbar LEDs for Farfisa

**Partial (23)**

- p.19 User organ sounds can be stored to the Preset Library: App Save makes a whole-program user preset; no organ section preset store
- p.19 LED graphs show the stored drawbar preset after program load: Slider positions show it; no LED graphs (PR #1820)
- p.19 Drawbar LEDs are unlit in Drawbar Live: No LEDs (PR #1820)
- p.19 Accurate chorus and vibrato scanner model: Default is own ASSUMED model; firmware scanner opt-in (PR #1827)
- p.19 Individual contact bounce per harmonic: Default path uses one band-pass key click; contact delays only in opt-in stages
- p.19 Tonewheel energy robbing compression: Not in the default path; opt-in processor stage only
- p.20 Percussion only on the B3 model: By default also sounds on B3 Bass and other models; B3-only is opt-in
- p.20 Vox drawbar labels printed above the drawbar LEDs: B3 footage labels shown for every model
- p.20 Eighth drawbar has no function (seven levels plus tone mix): UI shows nine active sliders for Vox
- p.20 Vox vibrato type and on/off shared by layers A and B: Sharing is opt-in and off by default
- p.20 Voice names are printed above the drawbars: No Farfisa register labels
- p.20 Drawbars act as on/off register switches: Only in the opt-in Farfisa processor; default treats bars as continuous levels
- p.21 Pulling a drawbar more than half out activates the register: Opt-in processor only
- p.21 Program display shows drawbar settings depending on Prog View mode: Each bar shows a number; no Prog View display
- p.21 Nine voices: Bass16, Strings16, Flute8, Oboe8, Trumpet8, Strings8, Flute4, Strings4, 2 2/3: Voice set only in the opt-in processor; default is a formant approximation
- p.21 V1, V2 and C3 are modelled on the original: Default uses the generic scanner model; firmware LFO opt-in
- p.21 Farfisa vibrato common to both layers: Type shared on load; on/off sharing is opt-in
- p.21 Pipe 1: all-purpose organ like B3 but without electromechanical behaviour and artifacts: A synthetic key click is still added on Pipe models
- p.21 B3 Bass has only the 16 ft and 8 ft bass drawbars: Default path sums all nine bars; two-bar behaviour only in opt-in stage; UI shows nine
- p.21 Preset on (default) uses stored drawbars, percussion and chorus/vibrato on-off: Drawbars only; percussion and vibrato have no separate live state
- p.21 All drawbar LEDs unlit in Drawbar Live: No drawbar LEDs (PR #1820)
- p.21 Press-and-hold PRESET also syncs: No hold gesture
- p.21 B3 swell also changes the tone character: Default is a level law; chain swell behaviour is opt-in

### 5. Piano (p.23-26)

**Missing (3)**

- p.24 Type LED flashes when the referenced piano is absent: no flashing type indicator
- p.25 List header shows type name, number of models of the type and index of the current one: browser has no n/total header
- p.26 Pedal menu shows a Sustain Only text for the TP-1 in that case: Settings shows no such label

**Partial (33)**

- p.23 Piano level faders are morph destinations: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only; faders show no morph state
- p.23 Holding ON about half a second solos the Piano (Organ and Synth off): separate S chip does the solo; no hold gesture on the power button
- p.23 Focused layer is marked by a blinking LED: steady highlight on the letter button, no blink
- p.23 Pressing a layer button also moves FX focus to that layer: layer letter does not touch effects focus; separate FX chip steps A/B
- p.23 New pianos downloaded from the vendor site are added with Nord Sound Manager: loads .ns4b banks and .npno/.sfz files; no download or writing into instrument memory
- p.24 Med adds pedal-down string resonance samples for the middle range: file strokes are played under the pedal; no test of per-size range; needs the user bank
- p.24 Lrg and XL have pedal-down resonance samples over the whole range: file strokes are played under the pedal; no test of per-size range
- p.24 Sml has no pedal-down string resonance at all: simulated resonance on Sml is only removed with --piano-type-gating (opt-in only)
- p.24 User piano sounds can be stored to the Preset Library and recalled from any program: Modern UI saves whole programs only; no Piano section preset store (classic panel code only)
- p.24 TYPE button selects the type of piano sound: category chips only set the engine type (timbre set); they do not switch to a model of that type
- p.24 Types: Grand, Upright, Electric, Clav/Harpsichord, Digital (and layered), Misc: all six present but the Misc chip is labelled Layer
- p.24 PIANO SELECT dial chooses a model within the current type: browser list with category filter; no dial or stepper in the bay
- p.24 Type LEDs follow the type of the selected model: B-layer chip after a browser pick not covered by a test
- p.24 A size letter is shown after the piano model name in the list and Program display (figures p.24-25): PianoLabel::row\_text is unit tested but nothing calls it; size appears only where an archive file name carries it.
- p.25 Shift + dial opens a LIST view of piano sounds: preset browser list instead
- p.25 List marks the current model with preceding and following ones: selected row highlighted; opens without centring on the current model (ASSUMED from code)
- p.25 INFO shows version number and exact size of the current model: no INFO view; size and version only as part of file names in the list
- p.25 Dyn Comp keeps the timbre dynamics and does not change the piano character: default is a master-bus envelope gain; per-voice firmware law only for v6 npno sounds, amplitude law opt-in
- p.25 Dyn Comp works with version 6 piano sounds only: older and non-npno sounds still get the engine compression; not disabled
- p.25 Version of a sound can be checked with INFO: no INFO view
- p.25 Added release is per note and depends on playing force: per-stroke firmware law is opt-in only (--firmware-piano-soft-release); default scales one time constant
- p.25 On electric pianos Soft Release instead damps the release sound a lot: same rule for all types; no EP-specific damping
- p.25 Soft Release disabled for Clavinet and Harpsichord: opt-in only (--piano-type-gating); chip stays enabled
- p.25 String Res switches the dedicated pedal-down samples (Med, Lrg, XL): by default pedal-down strokes ignore the switch; opt-in only (--firmware-piano-string-res)
- p.25 String Res disabled for incompatible pianos (Sml grands/uprights, electric): opt-in only (--piano-type-gating); chip never disabled
- p.25 Available only with a Triple Pedal or Single Pedal 2 connected: no pedal-type condition; noise follows any sustain pedal
- p.25 Pedal Noise disabled for incompatible pianos: plays for every piano type
- p.26 Acoustic Soft: dampens highs and emphasizes lows: default only cuts highs, no low emphasis; firmware filter opt-in only (--firmware-piano-timbre)
- p.26 Acoustic Mid: lows and highs de-emphasized, prominent midrange: default only adds a mid bell; no low/high cut
- p.26 Dyno settings belong to electric pianos only: Dyno 1/2 chips offered and applied on every type
- p.26 Clav Timbre models the four onboard EQ rocker switches: opt-in only (--firmware-piano-timbre, needs OS file); default uses the acoustic contour; three rocker chips; disabled in the plugin
- p.26 Seven Clav EQ combinations of Soft, Treble, Brilliant: default engine collapses them (6 and 7 to Bright); opt-in only for the real filters
- p.26 Unison adds transposed voices from neighbouring keys for a stereo effect: opt-in only (--piano-unison-fw); default detunes the same key

### 6. Synth (p.27-37)

**Missing (4)**

- p.28 INFO toggles the sample size and version in place of the category: no sample info screen
- p.33 The envelope view reads out attack, decay and release as times in ms or s: Amp A/D/R knobs in the Synth bay are labelled in percent.
- p.35 Five-page menu (general page plus four pattern pages) navigated with the left dial: no Arpeggiator menu in the Modern UI
- p.37 Vibrato menu with Rate, Amount and Delay Time on the three dials: no vibrato settings in the Modern UI

**Partial (176)**

- p.27 Synth display and three dials browse waves/samples and edit envelope, filter and other settings: replaced by sub-tabs, knobs and the browser; many settings have no widget
- p.27 In Extern mode the display and dials send program and parameter changes to external gear: engine only; no Extern controls in the Modern UI
- p.27 Synth level faders are morph destinations: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.27 Holding ON about half a second solos the Synth: separate S chip; no hold gesture
- p.27 Focused layer is marked by a blinking LED: steady highlight, no blink
- p.27 Pressing a layer button also focuses that layer effects: effects Syn tab always edits Synth A; B and C effects not reachable (PR #1813 adds them)
- p.27 One octave either way on full keyboard, wider range in smaller zones, always reaching the whole range: UI allows +/-2 regardless of zone; synth firmware limit is opt-in only (--synth-octave-limit) and not zone based
- p.28 Holding PSTICK/RNG picks the layer bend range in semitones from a list: footer offers only 2, 7, 12; engine has the whole list (1,2,3,4,5,7,10,12,-12,-24)
- p.28 Three modes: Samples, Analog, Extern: chips are Analog, Wavetbl, FM, Sample; no Extern mode in the Modern UI
- p.28 Shift+Mode enters Extern for MIDI control of external units: engine only; no Modern UI control
- p.28 PITCH/SMP opens an Osc Pitch view for Samples and Analog: SynthParam::PitchCents exists; no control in the Modern UI
- p.28 Pitch range -24 to +24 semitones: no UI control; loaded programs only
- p.28 Fine tune range +/-50 cents: no UI control
- p.28 Presets can be tweaked and stored as part of a program: app user preset file per PR #1830, not an instrument program slot
- p.28 Modified or user sounds can be stored to the Synth Preset Library: no Synth section preset store in the Modern UI
- p.28 More samples and Sample Editor custom samples can be downloaded to the instrument: loads bank and sample files; no download to instrument
- p.28 WAVEFORM then CAT and SAMPLE dials browse and select samples: browser with categories; no CAT/SAMPLE steppers in the bay
- p.28 BRIGHT filter switch on the dial adds high frequencies to a sample: SampleTimbre in engine; no control in the Modern UI
- p.28 Shift + dial opens a LIST view of the Sample Library: browser list instead
- p.28 Holding Waveform while turning Sample loads without the preset (KEEP EDITS): library path only; no gesture or toggle in the Modern UI
- p.28 Third dial in PITCH/SMP menu selects the sample option: no control in the Modern UI
- p.28 Natural uses the sample built-in dynamics: engine only, no UI selector
- p.28 No Dyn disables the built-in dynamics: engine only, no UI selector
- p.28 Fast Atk starts further into the sample, skipping the attack: engine only, no UI selector
- p.28 Analog mode covers classic waveforms, wavetables, FM and noise/bell: programs select them; Modern UI cannot choose a waveform
- p.28 OSC CTRL changes the sound according to the selected waveform: no OSC CTRL knob; the Detune knob writes only supersaw\_detune
- p.28 OSC CTRL can be modulated by the Oscillator Envelope: Env amount, attack, decay in UI
- p.28 OSC CTRL can be modulated by the LFO: LFO Ctrl chip; audible only on waves that read it
- p.28 OSC CTRL is morph controllable: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.29 Waveform Select shows the Types on the left dial: only mode chips; no Type/Category/Waveform selector
- p.29 Type Analog: single, dual, multi and noise waveforms: playable from programs; not selectable in the UI
- p.29 Type FM-H: harmonic FM algorithms: firmware FM voice opt-in only (--synth-fw-fm); default simplified FM; no UI selector
- p.29 Type FM-I: same algorithms with inharmonic ratios: opt-in only (--synth-fw-fm); no UI selector
- p.29 Type Wave: complex digital waveforms: default built-in wavetables; firmware bank needs --synth-wave-bank or OS file; no UI selector
- p.29 Middle dial picks the category, right dial the waveform: no category or waveform selectors (classic panel logic only)
- p.29 Shift+Waveform dial lists the waveforms or samples of the selection: browser lists samples only; no waveform list
- p.29 Pure waveform Sine: plays when a program stores it; not selectable in the Modern UI
- p.29 Pure waveform Triangle: plays when a program stores it; not selectable in the Modern UI
- p.29 Pure waveform Saw: plays when a program stores it; not selectable in the Modern UI
- p.29 Pure waveform Square: plays when a program stores it; not selectable in the Modern UI
- p.29 Pure waveform Pulse 33: plays when a program stores it; not selectable in the Modern UI
- p.29 Pure waveform Pulse 10: plays when a program stores it; not selectable in the Modern UI
- p.29 Pure waveform White Noise: plays when a program stores it; not selectable in the Modern UI
- p.29 Square Sub Saw: saw plus square one octave down: program only; no UI selector
- p.29 Pulse Sub Saw: saw plus 25 percent pulse two octaves down: opt-in only (--synth-fw-rare-waves); no UI selector
- p.29 Sine Sub Saw: saw plus sine one octave down: opt-in only (--synth-fw-rare-waves); no UI selector
- p.29 Sync waves restart one oscillator from another; OSC CTRL changes the synced pitch and timbre: Sync 0 opt-in only; others via program; no UI selector or OSC CTRL knob
- p.29 Chop waves window the synced wave with saw or square for a soft vocal tone: stages for stored waves exist; Chop names not exposed or tested by name; no UI selector
- p.29 Sync waveform Sine: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Triangle: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Saw: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Square: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Pulse 33: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Pulse 10: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Chop Saw: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Chop Saw 2: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Sync waveform Chop Square: stage picked from a program wave index; not selectable in the Modern UI
- p.29 Shape waves: OSC CTRL morphs the shape: no OSC CTRL knob or waveform selector
- p.29 Shape waveform Triangle: plays as saw by default (ASSUMED); no UI selector
- p.29 Shape waveform Saw: shaping opt-in only (--synth-fw-shape); no UI selector
- p.29 Shape waveform Square: from programs only; no UI selector
- p.29 Shape waveform Half Sine: from programs only; no UI selector
- p.29 Shape waveform Parabolic: from programs only; no UI selector
- p.29 Shape Square goes from 50 percent to very narrow pulse (PWM via LFO or envelope): no OSC CTRL knob; program or LFO/env only
- p.30 Shape Sine waves morph from pure sine to the target wave with OSC CTRL: no OSC CTRL knob or waveform selector
- p.30 Shape Sine waveform Pulse: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Shape Sine waveform Saw: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Shape Sine waveform Square: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Shape Sine waveform Squeeze: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Shape Sine waveform Fold: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Shape Sine waveform ESaw: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Shape Sine waveform ESquare: one of the ported stages (ESquare-class wave 6 opt-in); not selectable in the UI
- p.30 Multi waves: OSC CTRL sets detune between oscillators: only via the Detune knob/program; per-wave constants ASSUMED
- p.30 Multi Saw (unison pitch): all Multi waves share one stage with octave voices and ASSUMED per-wave intervals; no UI selector
- p.30 Multi Saw 8ve (octave apart): all Multi waves share one stage with octave voices and ASSUMED per-wave intervals; no UI selector
- p.30 Multi Saw 5th (fifth above): all Multi waves share one stage with octave voices and ASSUMED per-wave intervals; no UI selector
- p.30 Multi Saw 5th+ (octave and fifth): all Multi waves share one stage with octave voices and ASSUMED per-wave intervals; no UI selector
- p.30 Multi Saw 8ve 8ve+ (three octaves): all Multi waves share one stage with octave voices and ASSUMED per-wave intervals; no UI selector
- p.30 Multi Saw 8ve 5th+ (with sub octave): all Multi waves share one stage with octave voices and ASSUMED per-wave intervals; no UI selector
- p.30 Super Saw, Square, Bright, Organ: many oscillators for a rich sound: programs only; Modern UI has no Super selector
- p.30 Pink noise, softer than white: program only; no UI selector
- p.30 Red noise, more low end than pink: program only; no UI selector
- p.30 Bell: amplitude modulation; OSC CTRL sets modulator pitch: program only; no UI selector or OSC CTRL
- p.30 Wave category digital waveforms play across the keyboard range: built-in tables by default; no UI selector
- p.30 OSC CTRL has no effect on Wave waves: built-in wavetable path uses OSC CTRL as wavetable position; ignored only with the fixed/firmware path
- p.30 Wave waveforms are grouped in selectable categories: no category selection in the UI
- p.30 2, 3 and 4 operator algorithms (8 with unison): opt-in only (--synth-fw-fm); default FM is simplified; no UI selector
- p.30 OSC CTRL sets FM amount in all FM categories: no OSC CTRL knob
- p.30 Harmonic categories: Partial parameter sets ratio, 0.5 to 24: stored wave sets the ratio; no Partial control
- p.30 FM Harmonic A (2-op at P:1): opt-in only (--synth-fw-fm); no UI selector
- p.30 FM Harmonic B (3-op P:1:1, more first stage): opt-in only (--synth-fw-fm); no UI selector
- p.30 FM Harmonic C (3-op P:3:1): opt-in only (--synth-fw-fm); no UI selector
- p.30 FM Harmonic D (3-op P:1:1, more second stage): opt-in only (--synth-fw-fm); no UI selector
- p.30 FM Harmonic E (4-op, P:1 pair plus 1:1 pair): opt-in only (--synth-fw-fm); no UI selector
- p.30 Inharmonic categories: Pitch parameter sets ratio in semitones: no Pitch control for FM
- p.31 Inharmonic pitch range -12 to 48: stored value only; no control
- p.31 FM Inharmonic A (2-op at P:1): opt-in only (--synth-fw-fm); no UI selector
- p.31 FM Inharmonic B (3-op P:1:1, more first stage): opt-in only (--synth-fw-fm); no UI selector
- p.31 FM Inharmonic C (3-op P:3:1): opt-in only (--synth-fw-fm); no UI selector
- p.31 FM Inharmonic D (3-op P:1:1, more second stage): opt-in only (--synth-fw-fm); no UI selector
- p.31 FM Inharmonic E (4-op, P:1 pair plus 1:1 pair): opt-in only (--synth-fw-fm); no UI selector
- p.31 Filter TYPE button plus three display dials set Type, KBD Track and Drive: type chips and a Drive knob; no KBD Track control
- p.31 LP+HP: parallel 12 dB low-pass and high-pass: opt-in only (--synth-stage3); default plays it as LP12; no UI chip
- p.31 With LP+HP the FREQ knob is the LP cutoff and RES the HP cutoff: opt-in only; default treats RES as resonance
- p.31 KBD TRK is set with the middle dial: SynthParam::KbTrack; no Modern UI control
- p.32 Off: cutoff ignores the played note: no UI control
- p.32 1/3: cutoff follows a third of the pitch interval: no UI control
- p.32 2/3: cutoff follows two thirds of the interval: no UI control
- p.32 1: cutoff follows the note 1:1: no UI control
- p.32 FREQ knob is morphable: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.32 RES knob is morphable: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.32 High resonance self-oscillates with a pitch set by FREQ: not asserted by a test; depends on filter model, ladder only in part (ASSUMED)
- p.32 In LP+HP the display says FREQ HP for the RES knob: no LP+HP chip or relabel
- p.32 ENV AMT sets how much the filter envelope moves the cutoff: SynthParam::FilterEnvAmount; no Modern UI knob (Osc Env knob is the oscillator one)
- p.32 Drive steps off, 1, 2, 3 (low, medium, high): continuous percentage knob instead of steps
- p.32 GROUP copies filter settings to all layers and keeps later edits in sync: no GROUP control in the Modern UI
- p.33 Each envelope is opened with its own ENVELOPE button: Env tab shows Amp A/D/R and Osc A/D only
- p.33 Envelopes are drawn in the Synth display: no envelope graph (scope view only)
- p.33 Three dials set Attack, Decay, Release: no Osc Env Release and no filter envelope knobs; knob ranges 0-1 s
- p.33 Decay at maximum holds the level (sustain) until release: programs decode it; Modern Amp D/Mod D send at most 1 s so sustain cannot be set
- p.33 VELOCITY on: key velocity scales the oscillator envelope amount: no velocity toggle in the Modern UI
- p.33 ENV AMT is morphable: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.33 VELOCITY on: velocity scales the filter envelope: no Modern UI toggle
- p.33 VELOCITY on: velocity controls output level: no Modern UI control
- p.33 Four Amp velocity settings: off plus three increasing, shown by LEDs: AmpVelocity param; no selector or LEDs in the Modern UI
- p.34 RATE is morphable: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.34 MOD AMT is morphable: no morph assignment from the Modern UI (ProgramEdit::MorphDepth has no sender; morph pills only highlight and clear); plugin host params or a loaded program only
- p.34 LFO off with other settings kept (no destination lit): shown for loaded programs; Modern chips cannot select Off
- p.34 LFO WAVEFORM selects the shape: four chips Tri, Saw, Sqr, S&H
- p.34 Sawtooth 1 (ramp down): no chip for ramp down in the Modern UI
- p.34 GROUP applies LFO settings to all layers and syncs LFO phase and control: no Modern UI control; phase sync not implemented by the copy
- p.34 When synced the Rate knob picks a clock subdivision: Modern Rate knob still sends Hz while synced; no division control
- p.34 Voice area selects mono or polyphonic modes: no Mono/Legato control in the Modern UI
- p.34 MONO plays one note; envelopes restart from the current level on legato notes: restart-from-level not asserted; no UI control
- p.34 LEGATO plays one note; envelopes do not restart after decay point while overlapping: no UI control
- p.34 Legato glides only between overlapping notes: no UI control to enable Legato
- p.35 Lo/Hi apply to Mono and Legato only, not polyphonic: Prio select is offered in poly mode too; no test of poly behaviour found
- p.35 Glide slides pitch between notes; Mono and Legato only: no Glide knob in the Modern UI
- p.35 Constant rate: wider intervals take longer: no UI control
- p.35 Knob clockwise increases glide: no UI control
- p.35 Unison adds oscillators to the base sound (Unison selector): no synth Unison control in the Modern UI
- p.35 Level 1 subtle detuned pair; 2 and 3 more oscillators and wider: no UI control
- p.35 In Samples mode Unison layers detuned, panned copies of neighbouring samples: no UI control
- p.35 GROUP (Shift+Menu) shares arp settings across layers: no Modern UI control
- p.35 Three modes: Arp, Poly, Gate: no mode selector in the Modern UI; Run replays the stored mode
- p.35 Poly mode repeats the notes together: no UI selection
- p.35 Poly with larger range plays inversions in Direction order: no UI selection
- p.35 Gate mode gates sustained notes rhythmically at Rate: no UI selection
- p.35 Gate ENV parameter sets gate hardness: default firmware gate edge ignores ENV; no UI knob
- p.35 Shift+Arp Mode toggles PATTERN for all three modes: UI turns pattern on only by choosing a preset; no on/off toggle
- p.35 Custom patterns of varying length can be made: step gates editable; no length control
- p.35 Patterns are selected or defined in the Arpeggiator menu: 16-step grid and preset stepper in Arp tab instead of the menu
- p.35 RANGE knob: 0 plays only the held notes: UI offers only 1-4 octaves
- p.35 Range 0 in Poly retriggers the chord unchanged: UI cannot set range 0
- p.35 Range 1-4 octaves plus in-between values (e.g. two octaves and a fifth): chips only whole octaves; fraction law ASSUMED
- p.35 In Gate the same knob is ENV: soft at zero, hard on/off at maximum: no UI knob; chips keep octave labels
- p.35 Direction Up (default), Down, Up/Down, Random: no Direction control in the Modern UI
- p.35 Direction has no effect on Gate: engine behaviour; no direct test of direction independence
- p.35 Zig Zag: forward two, back one: no Modern UI control
- p.36 Length dial sets 2-16 steps: no length control in the Modern UI
- p.36 Position dial moves the edit cursor: clicking a cell replaces the cursor
- p.36 Accent page adds an accent per step shown with a triangle: no accent edit or marker in the Modern UI
- p.36 Pan page places each step Left, Center or Right: no pan edit in the Modern UI
- p.36 RATE knob sets arp rate shown as quarter-note BPM: no arp Rate knob or BPM readout in the Modern UI
- p.36 When synced the Rate knob selects the subdivision: no subdivision control in the Modern UI
- p.36 Shift+KB Hold excludes a layer from hold: no exclude control in the Modern UI
- p.37 Five vibrato sources from the Selector button: select offers Off, Wheel, AT, Delay; no On or Pedal
- p.37 ON: vibrato from note start: engine mode; not offered in the Modern select and no dedicated test
- p.37 PED: foot switch or Triple Pedal controls vibrato, assigned in Pedal menu: pedal function exists; PED source not selectable in the Modern select (PR #1794 for panel-following pedal)
- p.37 Rate 2.0 to 8.0 Hz: no UI control
- p.37 Amount 0 to 10: no UI control
- p.37 Delay Time 0.2, 0.7, 1.2 or 2.0 s: no UI control
- p.37 Vibrato Amount range and effect differ per sample: one shared amount law for all samples
- p.37 SOUND INIT resets synth parameters but keeps mode and waveform/sample: Modern Init chip does Layer Init (drops sample and waveform); SynthEdit::SoundInit has no control
- p.37 Sound Init also resets sample preset values to defaults: ASSUMED; no UI control
- p.37 Sound Init can be undone with UNDO: engine path undoable, but the app edit SynthEdit::SoundInit is not and has no control

### 7. Program (p.38-45)

**Missing (34)**

- p.38 Display shows the morph start and stop values during setup: No morph value readout
- p.39 Destination: Organ drawbars: Stored depths decoded but not played (morph-and-zones.md s4)
- p.39 Destination: Rotary speed: Not decoded as morph nor played
- p.39 Destination: Arp/Gate rate: No arp rate morph slot (only arp range)
- p.39 Morphs can be copied from one source to another (MON/COPY): Engine copy\_morph/paste\_morph only; no app control
- p.39 Morphs not applicable in Drawbar Live mode: No drawbar morph at all; drawbar\_morph\_applicable unused by playback
- p.39 Clear one assignment by closing the gap while holding Assign: No per-control assignment in app
- p.39 Shift + SET KEY moves the selected split point: No SET KEY control
- p.40 EXIT leaves the Master Clock page: No page exists
- p.40 Clock page shows 'external' and the incoming BPM when locked: BPM field updates; no external indicator
- p.40 Pressing TRANSP again deactivates the transposition (value kept): No on/off; user must step back to 0
- p.40 Memory Protect does not affect the Live programs: No Live store in app
- p.41 ABC soft button + dial picks characters; dial or PAGE moves cursor: No ABC picker; the app has a text field and NameEditor has no editing methods
- p.41 Abc mode: programs sorted by name: No alphabetical sort
- p.41 Page buttons jump to first program of the next category: No page control
- p.41 PAGE buttons step through program pages (8 pages of 8 per bank): No page controls; browser scrolls
- p.41 Short blink for any message, long blink for messages that are used: Single blink length, not drawn
- p.41 Focused preset marked 'E' (not yet loaded) on entering: No not-loaded marker
- p.41 Releasing the ABC soft button advances the name cursor to the next position: NameEditor has no editing methods; save overlay uses a plain text field
- p.42 Cancel reverts to the sound from before entering the library: Only UNDO of the last load
- p.42 Cancel in single layer view restores the earlier sound: No Cancel
- p.42 PROG VIEW cycles four display modes: No view switch
- p.42 View 4: the eight programs of the current page with current highlighted: No page view
- p.42 Loaded preset location and name shown per section or layer: Headers show sound source names, not preset name or location
- p.42 Preset Name state resets when a program loads: No toggle in app
- p.42 Muted layers show a single LED; focused layer LED graph blinks: No solo indication beyond chip
- p.43 Hold MON/COPY and turn a knob to see the value without changing it: No monitor mode
- p.44 Aux KB assignment saved per program: Not decoded or stored in program files
- p.44 Eight program buttons select the programs of the current page: No 1-8 buttons
- p.44 Page mode (default) versus Numeric Pad mode: No Num Pad navigation
- p.44 In Num Pad mode two presses enter a program 11-88 of the bank: Not implemented (browser search accepts codes)
- p.44 PAGE/BANK and dial work the same in both modes: No Num Pad mode
- p.44 Live programs are always selected directly with 1-8: No Live/number buttons
- p.44 Display shows a dash while waiting for the second digit: Not implemented

**Partial (104)**

- p.38 Program holds all panel settings except Master Level and temporary Solo / Section Edit: Store (PR #1830) omits SUSTPED, PSTICK, KB Hold, GLOBAL FX flags, Aux KB, Extern
- p.38 Program includes Aux KB and Extern menu settings: Menu values are kept in app prefs only; not decoded from or written to program files
- p.38 Three morph sources: mod wheel, aftertouch, control pedal (pills in the ribbon): Engine plays all three (morph.rs tests); app pills only highlight, cannot assign
- p.38 Hold Morph Assign and move a control from start to end value to set a morph: No widget sends ProgramEdit::MorphDepth; only plugin host params (levels, synth cutoff) and loaded programs set depths
- p.39 Several parameters and later additions can be assigned to a source: No assignment from app controls
- p.39 Double-tap Morph Assign latches assign mode: Single click toggles a highlight mode; nothing is assigned
- p.39 EXIT leaves morph latch mode: Escape closes overlays only; latch ends by clicking the pill again
- p.39 LED faders show morph start/end and the live value of layer levels: Modern fader shows only the set value; no start/end; PR #1820 adds level ladders
- p.39 Green morph LED lit on every parameter that has a morph assigned: Ring marks all morphable knobs while a source is selected, not the assigned ones
- p.39 Drawbar LEDs follow a morph being performed: Drawbar morph not played; no drawbar LEDs (PR #1820 adds them)
- p.39 Holding Split ON/SET opens the Keyboard Split page: Only a Screen variant; app has no split page although the chip tooltip mentions one
- p.39 Each of the three split points can be set to a key position: Engine and plugin params only; no point editor in app
- p.39 A split point can be deactivated individually: No app control
- p.39 11 split positions from C2 to C7: Engine table only; no app selector
- p.39 Split page: Note and xFade rows toggled by soft button, point picked by soft button, dial edits: No split page in app
- p.39 LEDs above the keyboard always show which split points are active: Rail shows four equal zones, not the real key positions
- p.39 xFade selectable per split point: No app control; programs and plugin params only
- p.39 Master Clock syncs Synth LFO: Program-loaded LFO clock sync under the firmware LFO needs an opt-in switch (PR #1558)
- p.39 Different subdivision per synced function: Engine keeps per-function divisions; app has no division choice (no arp rate, delay or Mod 1 sync controls; PR #1813 adds FX ones)
- p.40 Hold TAP/SET opens the Master Clock tempo/settings page: No page; top-bar BPM field and TAP/PED buttons only
- p.40 Tempo is stored with the program on Store: Written by the .ns4p store (PR #1830); no test asserts the tempo through the app
- p.40 Incoming MIDI clock on DIN or USB takes over the Master Clock automatically: Opt-in checkbox (off by default), standalone only
- p.40 KBS option selectable on the clock page (KBS soft button): Enum only; no app control; value comes from the loaded program
- p.40 KBS On: clock resets when keys are played after all were lifted: Tested but restart is opt-in (--pump-clock-kbd-restart) and only the PUMP word; PR #1817 adds arpeggiators
- p.40 KBS Soft: reset only if more than a quarter note passed after keys lifted: Same opt-in and scope as On (test value\_1\_restarts\_only\_a\_beat\_after\_the\_last\_key\_up)
- p.40 Hold TRANSP and turn the dial to set the value: Replaced by -/+ chips; no hold/dial gesture
- p.40 STORE saves an edited program to a bank location: Save window writes a .ns4p user preset; no bank/page/slot location; plugin keeps no file
- p.40 STORE saves a preset to a preset bank location: No app path to store a section preset (classic model only)
- p.40 Memory Protect (default on) blocks storing until set Off in System menu: Toggle exists but the Save window never checks it
- p.40 Store button blinks and display shows program name and location after first press: Modal dialog instead; no location shown, no blink
- p.40 Choose the store location with dial or PAGE/BANK: Only a four-entry bank label list; no location
- p.40 Store to a Live location by pressing LIVE MODE after STORE: Classic model only; no app control
- p.40 Audition the program at the target location by playing while storing: No target location selection or audition
- p.41 Assign one of the category list to the program (Cat): Six app-made categories, not the instrument list (name.rs CATEGORIES); not written to the .ns4p
- p.41 STORE then chooses the location, STORE again confirms: No location step
- p.41 PROGRAM dial sets menu values and enters name characters: Menus use drag values and dropdowns; names typed
- p.41 Hold Abc and turn dial to jump to a letter or digit: Text search only
- p.41 Cat mode: programs grouped by their category: Categories guessed from title words, not the stored category
- p.41 Hold Cat to pick a category from an alphabetical list: Click list of app categories, not the instrument list
- p.41 PAGE buttons switch categories in category/menu views: Click filters / settings tabs; no buttons
- p.41 Shift + Page (BANK) switches program bank: Bank filter rows only; no step buttons
- p.41 MIDI LED blinks on incoming MIDI (DIN or USB): Logic exists (activity\_led\_blinks\_on\_change\_only) but Modern UI draws no LED
- p.41 EXTERN LED blinks on MIDI out of the Extern channels: Not drawn in Modern UI
- p.41 Very long EXTERN blink for Send On Load at program change: Timer in classic model; no LED drawn
- p.41 User sounds can be stored to the Preset banks: No app control to store a section preset
- p.41 Load a preset into a single layer keeping the others: Browser always loads the whole section (single = None)
- p.42 PAGE/BANK jump between preset banks: Filter rows only
- p.42 Num and Cat sort modes; selected category shown: Category filter by name heuristics; no Num/Cat toggle
- p.42 PAGE switches categories; hold Cat picks from a list: Click selection only
- p.42 Shift + Preset Library (Single Layer) loads into the focused layer: Engine supports single; app never passes a layer
- p.42 Single layer view: nothing loads until the dial is turned: No single-layer view
- p.42 Choose another layer and keep loading without leaving the view: Keep-open exists for section loads only
- p.42 STORE then a Preset Library button opens Store Preset To: Unreachable in app
- p.42 Pick preset location with dial or PAGE/BANK: No UI
- p.42 EXIT cancels, STORE again confirms the preset store: No UI
- p.42 Preset Library button then STORE also works: No UI
- p.42 Shift+Store then a library button names and categorises a preset: No app preset store
- p.42 Same procedure for single- and multi-layer presets (section with all layers and FX): Capture tested (a\_stored\_organ\_preset\_reloads\_into\_the\_same\_panel\_state); no UI
- p.42 View 1: name and number, parameter hints below: Top-bar pill shows name/number; knobs show own values; no hint area
- p.42 View 2: small name plus current selection per focused layer; hints override temporarily: Bay headers show the sound of the focused layer
- p.42 View 3: whole program configuration of all sections and layers: Only inside the browser inspector
- p.42 Shift+Prog View toggles to showing the sound source instead: Source is always shown; no toggle
- p.42 SOLO: only one layer heard at a time, chosen with layer buttons: App S chip solos a whole section by switching other layers off
- p.42 Exit solo with Shift/Exit or SOLO: Chip only; restores layer A of other sections, not the previous state
- p.42 Shift+Solo UNDO reverts certain operations: Top-bar button; standalone only, plugin has no engine undo
- p.42 Undo: Synth LFO/Filter/Arp group function: No Synth group function in app
- p.42 Undo: Organ/Piano/Synth FX group: App FX tabs send plain Sharing edits that record no undo
- p.42 Undo: effect Global on/off: Same: app edits bypass undo
- p.42 Undo: All FX Off: App Effects power switches racks without recording undo
- p.42 Undo: copy/paste: No copy/paste in app (PR #1788)
- p.42 Undo: program change away from an edited program: App LoadProgram calls apply\_program, not undoable
- p.42 Display names the undoable operation; UNDO soft button confirms, Exit cancels: Undoes at once with a generic toast
- p.43 While SECTION EDIT is held, edits apply to all layers of that section: No Section Edit control in app
- p.43 Double-tap for sticky Section Edit: Model only
- p.43 Press again or Shift/Exit to leave sticky mode: Model only
- p.43 Layer Init All: only Piano A on, no effects: No app control for All (+ New only renames)
- p.43 Piano init of a grouped section leaves effects per layer: Group mode (fx\_sharing) is not cleared
- p.43 Synth init leaves grouped parameters/effects per layer: Group mode not cleared
- p.43 Single layer preset load leaves the other scene state unchanged: Engine only; app cannot do a single layer load
- p.43 Copy a layer (MON/COPY + layer button): No app control (PR #1788 adds right-click)
- p.43 Copy a single effect unit (MON/COPY + effect ON): Engine copies the whole chain, not one unit; no app control
- p.43 Copy a morph (MON/COPY + assign button): No app control
- p.43 Copy a program or Live program (MON/COPY + program button): No app control
- p.43 PASTE (Shift+Mon/Copy) + target button pastes: No app control (PR #1788 layers only)
- p.43 Layers, effects and morphs paste within the same or another program: Clipboard survives program changes; no app control
- p.43 Paste onto a layer in the same program can Swap instead, toggled by soft button or repeated press: No app control (PR #1788)
- p.44 Aux KB LED under each fader marks Aux layers: One Aux chip for the focused layer only (PR #1820 adds LEDs)
- p.44 Shift + button or knob reaches the printed secondary function: No Shift layer in Modern UI; some functions have direct chips
- p.44 Holding a button for a while triggers its Shift function: Gesture model not used by the Modern UI
- p.44 Eight Live program locations: LIVE chip disabled; reachable only by a received MIDI Program Change
- p.44 Edits to a Live program are stored automatically on leaving: Only via Program Change path; not on arbitrary edits
- p.44 Live edits survive power off: Live slots held in memory / backup export; not persisted by the app
- p.44 LIVE MODE then 1-8 selects a Live program: Chip disabled
- p.44 Store a Live program to a bank location: Save stores the sounding program; no Live selection in app
- p.44 Store a regular program to a Live location: No app control
- p.44 Shift+Live Mode toggles NUM PAD: Field only; no logic or control
- p.45 Shift+Program 3 enters Organize: Tab exists, actions read Not available yet
- p.45 Organize reorders Presets the same way as Programs: Library functions only; no app action
- p.45 Swap exchanges two program positions: No app action
- p.45 Dial picks source then destination; Ok completes: Location field only; Swap/Ok disabled
- p.45 Undo button cancels a Swap or Move in progress: No app action
- p.45 Move relocates a program: No app action
- p.45 Move shifts the programs in between by one, changing page membership: No app action
- p.45 Level offset belongs to the program: Not decoded from or written to program files; app-wide setting

### 8. Extern (p.46-47)

**Missing (1)**

- p.46 Extern Channel page has a fourth soft button labelled Thru: Shown only in the page figure, function not described; no Thru item in the MIDI menu

**Partial (23)**

- p.46 Extern mode in the Synth section controls external MIDI gear from a layer: No app control; plugin host params only; programs do not enable it
- p.46 Extern layer is on/off, zoned and given pedal/stick like any layer: Unreachable in standalone app
- p.46 Program change, CC and other Extern settings set in the Extern menu: Menu works but Extern mode cannot be enabled in the app
- p.46 Those settings send automatically when programs change: Needs an enabled Extern layer
- p.46 Extern channels are global, Extern menu settings are per program: Both kept as app prefs; none per program
- p.46 Activate: Synth on, pick layer A/B/C, Shift+Synth Mode (EXTERN): Edit exists, no Modern UI control
- p.46 Extern channel page: soft buttons pick layer, dial picks channel 1-16: Menu field, default channels per layer; soft buttons n/a
- p.46 Octave shift transposes the MIDI notes sent by an Extern layer: Engine field only set in tests; synth octave chips do not drive it
- p.46 Shift range depends on the external range and zone: Notes past 0-127 dropped; no range limit on the control
- p.46 Extern layer only sends notes played in its zones: Unreachable in standalone app
- p.46 Up to three Extern layers; Extern layers make no internal sound: No app control
- p.46 SUSTPED/PSTICK per Extern layer decide whether sustain and bend are sent, with LEDs: Sus/PB chips exist but Extern cannot be enabled in app
- p.47 Synth display dials give CC VAL 1, CC VAL 2 and Program: No app dials; plugin host params only
- p.47 CC VAL dials send CC messages: No app dials
- p.47 CC numbers 1 and 2 (0-119) chosen in Extern menu page: Menu only; nothing in app sends them
- p.47 CC VAL dials set the initial values sent when the program loads: Values not stored per program; no dials
- p.47 PROGRAM dial sends Program Change to the external unit: No app dial
- p.47 Optional Bank Select messages defined in the Extern menu: Menu only; needs Extern layer
- p.47 Send On Load transmits CC/program when a program loads: Toggle in menu; Extern cannot be enabled in app
- p.47 Layer fader sends CC7 volume 0-127 in Extern mode: Unreachable in standalone app
- p.47 Arpeggiator with all controls and Pattern generates outgoing MIDI: Opt-in checkbox and no Extern control
- p.47 Notes received on the Global channel are echoed to the Extern channels: Needs an Extern layer, not settable in app
- p.47 Extern menu 'Echo Global To Extern Channel' gates the echo (hardware default Off): Menu exists; default On, differs from manual

### 9. Effects (p.48-53)

**Missing (6)**

- p.48 FX focus follows the layer button pressed in Organ/Piano/Synth: Layer letter click does not move FX focus
- p.51 Drive LED shows overdrive active: No drive LED
- p.52 ACTIVE LED on the compressor unit: Panel figure only (assumed to show gain reduction); not in the panel inventory or app
- p.53 Rotary speed controllable continuously by morph (Assign + speed button): No rotary speed morph
- p.53 MORPH LED shows an active rotary morph: No rotary speed morph
- p.53 Close Mic stored per program: Not decoded from or written to program files

**Partial (33)**

- p.48 Any layer can be routed to the Rotary Speaker: No TO ROTARY or ORGAN routing control in app (PRs #1813, #1820)
- p.48 Focus reaches every layer of a section: Synth tab always edits Synth A; B and C unreachable (PR #1813)
- p.48 Yellow FX FOCUS LED by each section ON button and in the FX section: FX chip and tab highlight only
- p.48 Group mode lights all LEDs of the section; layer mode only the focused one: Tab highlight only
- p.48 Shift+On sets Delay, Compressor or Reverb Global, each on its own: Glb tab switches all three together with Organ as source and off on leaving (PR #1813)
- p.48 Shift + ORGAN FX focus button is LAYER FX OFF: all layer effects off: From the panel figure; engine all\_fx\_off is tested but no app control calls it
- p.49 Shift+Selector gives VARIATION or PED for each type: No app control (PR #1813)
- p.49 With A-Pan, Trem, LFO-Wah or Pump, turning Rate clockwise (Mst Clk) syncs Mod 1: No app control (PR #1813); program load only
- p.49 Synced Rate shown as clock subdivisions: Rate knob shows Hz only
- p.50 Shift+Selector gives each effect a VARIATION: No app control (PR #1813)
- p.50 TEMPO knob sets the delay time: No delay time knob in app (PR #1813)
- p.50 Delay Global (Shift+On) for all sections: Only via the combined Glb tab
- p.50 With Mst Clk, tempo shown as subdivisions: No app control or readout
- p.50 TAP TEMPO button sets the delay time from taps: No delay tap in app or engine (top-bar TAP sets Master Clock only; PR #1813)
- p.50 Tapping never pitches existing repeats, even in Analog mode: Covers clock tap; no delay tap
- p.50 Selector picks an effect for the delay feedback loop: No app control (PR #1813)
- p.51 Shift+Selector gives each delay effect a variation: No app control
- p.51 Delay filter section selectable: No app control (PR #1813)
- p.51 Shift+Tempo clockwise turns Delay Master Clock sync on: No app control (PR #1813)
- p.51 Swing, triplet and dotted divisions: Swing uses a placeholder ratio by default (OQ72)
- p.51 EQ: Bass 100 Hz, Treble 4 kHz, +/-15 dB: app Low/High knobs -15..15; band centres in fx/tables.rs, no dedicated test of them
- p.51 Mid sweepable 200 Hz to 8 kHz with morphable FREQ knob: No Mid FREQ knob in app (PR #1813)
- p.51 Three amp models picked with the Amp Model selector: No app selector (PR #1813)
- p.52 TO ROTARY sends the focused layer to the Rotary Speaker: No app control (PR #1813)
- p.52 LP24 resonant low-pass with morphable FREQ and RES: No app selector, FREQ or RES (PR #1813)
- p.52 LP24 usable as pedal wah by morphing cutoff with control pedal: Playback only; no morph assign in app
- p.52 HP24 resonant high-pass with FREQ and RES: No app control
- p.52 Compressor Global (Shift+On): Only via the combined Glb tab
- p.52 Reverb Global (Shift+On) applies to all layers: Only via the combined Glb tab
- p.53 Organ is routed to the Rotary with the ORGAN button: No routing button in app (PR #1820); programs and host param set it
- p.53 Piano/Synth routed with TO ROTARY in the Amp/EQ unit: No app control (PR #1813)
- p.53 STOP MODE: slow position stops the rotors: App Stop chip is cleared by Slow/Fast (PR #1820)
- p.53 Shift+Stop Mode ANGLE picks fixed stop positions from a list: No app control (PR #1820)

### 10. MIDI (p.54-56)

**Missing (10)**

- p.54 Initial Program Change, Bank Select, Volume and CC values stored per program (Store): Extern block of a program is not loaded or stored; values are global app settings
- p.55 Aux KB settings are stored per program: Aux KB is not read from or written to programs; it is a global setting
- p.55 Record a performance including pedals, morphs and panel actions on the Global channel: no MIDI output port and no CC/NRPN transmission of panel actions
- p.56 Release velocity is transmitted: note off is always sent with velocity 0
- p.56 Synth preset selection by PC (MSB 2, LSB 0-3): preset bank Program Changes are queued but not loaded
- p.56 Piano preset selection by PC (MSB 3, LSB 0): preset bank Program Changes are queued but not loaded
- p.56 Organ preset selection by PC (MSB 4, LSB 0): preset bank Program Changes are queued but not loaded
- p.56 Changing a Live slot sends Bank Select plus Program Change: only library program loads announce a PC (MSB 0)
- p.56 Changing a Preset sends Bank Select plus Program Change: preset loads send nothing
- p.56 Incoming preset PC selects the preset without activating a section that is off: preset Program Change is not acted on

**Partial (33)**

- p.54 Global channel receives: external control of the whole instrument like its own keyboard: many panel CC/NRPN parameters are not received (see appendix rows)
- p.54 Global channel transmits keyboard, pedal, wheel, stick, aftertouch and panel knob actions: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called); panel knob moves are not turned into CC/NRPN
- p.54 Extern channels are transmit-only: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.54 A Synth layer can be switched to Extern mode and used like a normal layer for external gear: no EXTERN control in the app UI (only plugin parameter midix\_xon); no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.54 Extern layers can be given keyboard zones: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.54 Octave Up/Down applies to an Extern layer: extern octave\_shift is only set by tests; no UI or host control writes it
- p.54 SUSTPED and PSTICK apply to an Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.54 PROGRAM dial selects the external device program; CC values adjusted from the Synth display: ExternProgram/ExternCc edits are never sent by the app UI (plugin parameters only); no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.54 Extern layer level fader transmits CC7 Volume: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.55 Send On Load: stored PC, bank, volume and CCs sent when the program is selected: program's own Extern values not decoded; no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.55 Two extra user-defined CC numbers with values sent along: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called); values have no control in the app UI
- p.55 Extern layers are independent and can act on the same or different zones at once: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.55 Panel Transpose also transposes Extern MIDI output: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.55 Master Clock follows incoming MIDI clock automatically (DIN and USB input): opt-in, default off (hardware automatic); plugin follows host tempo instead
- p.55 Master Clock page shows "external" plus incoming BPM: CLK pill shows the tempo but no external-lock indication
- p.55 Echo Global To Extern Ch re-routes incoming Global notes to Extern channels when On: app default On (manual Off); no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.55 Extern layer KB zone limits which incoming notes are re-routed: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.55 Set Local Off, CC & NRPN and Ctrl Send/Receive, then play back to reproduce the performance exactly: settings exist but most parameters (and all NRPN) are not applied on playback
- p.55 Effect of Transpose on recorded MIDI follows Transpose MIDI At: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Note On / Note Off transmitted: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Pitch Bend transmitted: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 MIDI menu decides whether Control Change is sent and/or received: receive side works; send side has no output port
- p.56 Organ Swell pedal sent and received as CC4: receive works; no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Control pedal sent and received as CC11: receive works; no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Sustain pedal sent and received as CC64: receive works; no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Triple Pedal 2 sustain also sent as CC64: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Almost all front panel knobs and buttons sent and received as CC or NRPN: only a few CCs are received, no NRPN map, nothing from the panel is sent
- p.56 Keyboard velocity transmitted: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Channel aftertouch transmitted: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called) (app has an on-screen aftertouch strip)
- p.56 Changing a Program sends Bank Select plus Program Change: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.56 Extern Program Change changes external gear without altering instrument state: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called); no dial in the app UI
- p.56 Local Off also disconnects the panel from the sound engines (MIDI only): panel edits still drive the engine and are not transmitted
- p.56 NRPN setting must be Send/Receive for full panel control with Local Off: NRPN registers decoded but mapped to no parameter

### 11. Menus (p.57-64)

**Missing (10)**

- p.57 Output bus, Extern and Aux KB settings are stored per program, the rest globally: all menu values are global app settings (plugin: host project state)
- p.57 Reset All leaves per-program settings (Aux KB, output buses) untouched: Reset All resets Aux KB and bus assignments too, which the manual says stay
- p.58 Program Levels adjustment is kept by storing the program: program level offset is not written into stored programs
- p.58 Store the program to retain Aux KB settings: Store does not write Aux KB
- p.59 Per Program bus assignments are stored with the program: bus assignments are global app settings
- p.59 Bus page labelled Inactive in Global mode: app lists both modes' rows with no inactive state
- p.59 Out soft button shows physical output number per bus: action shown disabled in the app
- p.60 Percentage readout while operating the pedal with the page open: no readout; PR #1798 adds bars for the triple pedal only
- p.60 Display bars show one or three pedals filling as pressed: PR #1798 adds it
- p.64 Upload programs or presets from the instrument to a computer (USB): no device communication; only files are read

**Partial (55)**

- p.57 Memory Protect On/Off (default On) blocks Store of programs and Synth presets: toggle exists but no Store path in the app UI checks it
- p.57 Version page shows OS version and, via the dial, hardware version: row is UI-only and shows no version value; PR #1815 adds the app version
- p.58 Program Levels adjusts the level of all layers of the loaded program: applied as an engine output offset, not by changing layer levels
- p.58 Aux KB Enable Off (default) / On per program: works but is global, not per program
- p.59 Each bus selectable from 1-2, 3-4, 1, 2, 3, 4, 12+34: engine works; outputs 3-4 are silent in the standalone app (renders 1-2 only), plugin aux bus carries them
- p.59 Single output gives mono; piano sounds and stereo effects adapted for mono use: plain L+R sum only; no mono-optimised piano or effect processing
- p.59 12+34 copies the signal to both pairs as a monitor feed: engine works; outputs 3-4 are silent in the standalone app (renders 1-2 only), plugin aux bus carries them
- p.59 Organ output channel / bus selection: engine works; outputs 3-4 are silent in the standalone app (renders 1-2 only), plugin aux bus carries them
- p.59 Rotary output: fixed choice, arrow (follow Organ) or Auto (default): single Auto/follow entry, no separate arrow; outputs 3-4 are silent in the standalone app (renders 1-2 only), plugin aux bus carries them
- p.59 Piano A / B output channel or bus, B arrow (default) follows A: engine works; outputs 3-4 are silent in the standalone app (renders 1-2 only), plugin aux bus carries them
- p.59 Synth A / B / C output channel or bus, B/C arrow (default) follows the left layer: engine works; outputs 3-4 are silent in the standalone app (renders 1-2 only), plugin aux bus carries them
- p.59 Output Overview page: all settings on one page, bus or output numbers, Prog icon, rotary icon: no overview page; settings listed page by page
- p.60 Control pedal Type: Nord EP (default), Roland, Yamaha, Korg, Fatar, Nord SP-2: selectable but has no effect (no brand calibration or SP-2 handling)
- p.60 Swell pedal Type: Nord EP (default), Roland, Yamaha, Korg, Fatar: selectable but has no effect
- p.60 Sustain Type Nord SP-1 (default) / SP-2 / TP-1 / Normally Open / Closed: engine default is SP-2 until the menu is touched (hardware SP-1); conditions CC64 input
- p.60 TP-1 Left and Mid function settings (same list as TP-2 without Control), only when Type is TP-1: no TP-1 Left/Mid input in the app (CC66/67 drive the TP-2 functions); rows shown regardless of Type
- p.60 Left/Middle: Panel Assigned follows Mst Clk tap, Layer Scene II, synth vibrato or PED pump lit on panel: only Mst Clk tap is set from the panel; PR #1794 follows the other lit functions
- p.60 Left/Middle: Pump: PED pump ducking needs opt-in switch; PR #1792 makes it default
- p.61 Rotor pedal Type/polarity: SP-1 (default), Normally Open, Normally Closed: selectable but has no effect
- p.61 Rotor pedal Func: Rotor Toggle (default) / Rotor Hold: standalone app has no input for this jack; only plugin host parameters
- p.61 Foot switch Type: Single Open/Closed, Dual Open/Closed: selectable but has no effect
- p.61 SW A function: ten choices (User Assigned, Scene Hold/Toggle, Pump, Tap, Vibrato, Program Up/Down, Rotor Hold/Toggle): standalone app has no input for this jack; only plugin host parameters
- p.61 SW B: second switch of a dual pedal, same choices, ignored for single pedal: SW B press only via plugin parameter menx\_fsb; no standalone input; single-pedal type not enforced
- p.61 Pedal Overview page: all pedal settings on one page, dash for unconnected pedals: no overview or connection detection
- p.62 Layer B/C channel value arrow meaning follow Layer A: no arrow value; only the Sect On toggle gives this
- p.62 Extern A/B/C transmit channels, defaults 13/14/15, Off possible, global across programs: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.62 CC Type: CC or CC & NRPN (default): NRPN has no parameter map, so no panel effect
- p.62 Ctrl: Off / Send / Receive / Send & Receive (manual default Off): default is Send & Receive; send side has no port
- p.62 Dev group (bend, wheel, aftertouch, sustain, control, swell, volume) filtered separately, default Send & Receive: receive works; send side has no port
- p.62 PC Ext: PC and Bank Select for Preset Library banks: filter works but preset selection by PC is not acted on or sent
- p.62 Transpose MIDI At: Out applies transpose to sent notes, not incoming: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.62 MIDI Overview page: all MIDI settings on one page: no overview page; focus action shown disabled
- p.63 Menu has A/B/C entries per item; settings saved with program except channels: settings are global, not saved with the program
- p.63 Echo Global To Extern Ch Off (default) / On: default is On
- p.63 Device and pedal filters also apply to re-routed MIDI: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.63 Keyboard Velocity Soft / Mid (default) / Hard per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.63 Bank Select MSB (CC0) 0-127 or Off (default): no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.63 Bank Select LSB (CC32) 0-127 or Off (default): no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.63 Program Change value 0-127 (default 0), also set by the Synth display dial: menu row only in the app; no display dial; no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.63 MIDI CC#1 / CC#2 numbers 0-119 (default 2) per layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.63 CC values controlled and stored from left and middle Synth display dials: no CC VAL dial in the app UI (plugin parameters only); not stored in program
- p.64 Device MIDI Mod Wheel On (default) / Off per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Device MIDI Aftertouch On (default) / Off per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Device MIDI Control Pedal On (default) / Off per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Device MIDI Swell Pedal On (default) / Off per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Device MIDI Volume Pedal On (default) / Off per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Stick and sustain MIDI switched by PSTICK and SUSTPED in the Synth section: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Volume pedal data only when swell pedal func is Volume; swell and volume may both be sent: Volume mode sends CC7 only, never both; no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Send On Load Off (default) / On per Extern layer: no MIDI output port: engine queue is never sent (standalone has none, plugin send\_midi\_out not called)
- p.64 Organize and name programs and presets: separate nord-manager app works on backups; presets and in-app organize not covered ("Not available yet")
- p.64 Download piano sounds into the instrument piano memory: only merging local bank/bundle files; no online library download
- p.64 Download samples into the sample memory: local files only; no online library download
- p.64 Download presets into Organ/Piano/Synth preset memory: local bank/bundle merge only
- p.64 Back up the entire instrument: export of edited .ns4b exists in code but has no button in the app; no device backup
- p.64 Restore the instrument to a previous state: opening a backup loads it in the emulator; no restore to a device

### Appendices (p.65-76)

**Missing (53)**

- p.65 Create custom sample instruments from recorded or dropped WAV/AIFF files: no sample editor or .nsmp writer
- p.65 Built-in recording: no recording
- p.65 Drag and drop single or multiple samples onto keys; automatic and manual import: no mapping of audio files to keys into a sample instrument
- p.65 Set start, stop and loop points in a waveform editor: no waveform editor
- p.65 Edit multiple zones at once and use silent zones: no zone editor
- p.65 Transfer the sample to the instrument: no transfer
- p.66 5-pin MIDI Out sends to external devices: no MIDI output port
- p.68 CC31 Section FX Focus: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC118 Section Edit: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC13 / CC14 Organ A / B Level: constants only, not dispatched
- p.68 CC34 / CC63 Piano A / B Level: constants only, not dispatched
- p.68 CC43 / CC37 / CC39 Synth A / B / C Level: constants only, not dispatched
- p.68 CC9 / CC2 Organ Section Enable Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC80 / CC81 Organ Layers Enable Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC82 / CC83 Organ Layers Focus Scene I / II: CC82 received and ignored, CC83 not handled; no focus state
- p.68 CC12 Organ Octave Shift: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 2:16 Organ Model: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 2:18 / 2:21 / 2:22 / 2:23 Organ Percussion enable, harmonic, speed, level: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 2:19 / 2:20 Organ Vibrato type and enable: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC33 / CC3 Piano Section Enable Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC72 / CC88 Piano Layers Enable Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC109 / CC112 Piano Layers Focus Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC35 Piano Octave Shift: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 2:32-34 Piano Type / Model / Variation: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 2:40-44 Piano Unison, Timbre, Dyn Comp, KB Touch, Acoustics: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC40 / CC41 / CC36 Synth A / B / C Pan: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC42 / CC5 Synth Section Enable Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC61 / CC75 Synth Layers Enable Scene I / II: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC115 / CC119 Synth Layers Focus Scene I / II: CC115 received and ignored, CC119 not handled; no focus state
- p.68 CC44 Synth Octave Shift: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC48 Synth Glide Rate: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 3:16 / 3:17 / 3:18 Synth Voice Mode, Priority, Unison: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 3:19 / 3:20 Synth Vibrato Mode and Delay Time: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC45 / CC46 Synth Vibrato Amount and Rate: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC15 Synth Vibrato Pedal: only via a pedal assigned to Synth Vibrato, not as CC15
- p.68 CC52 / CC53 / CC57 Synth Osc Envelope Attack, Decay, Release: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC56 / CC55 / CC47 Synth Osc Ctrl, Pitch Coarse, Pitch Fine: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 3:33 / 3:32 Osc Envelope to Pitch and Velocity: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 3:49 / 3:50 / 3:51 and CC25 Filter Drive, KBD Track, Type, Group: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC49 / CC50 / CC51 / CC73 and NRPN 3:64 Filter Envelope A, D, R, Amount, Velocity: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC68 / CC69 / CC71 and NRPN 3:56 Amp Envelope A, D, R, Velocity: not received; engine has no dispatch and panel moves are not transmitted
- p.68 NRPN 3:72 / 3:74 / 3:75 / 3:73 Arp mode, direction, zigzag, pattern on: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC74 / CC76 / CC77 Arp/Gate Rate, Range, Run: not received; engine has no dispatch and panel moves are not transmitted
- p.68 CC79 and NRPN 3:80 / 3:81 and CC54 LFO Rate, Waveform, Destination, Amount: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 3:8 / 3:4 / 3:2 Sample Bright, Category/Sample, Waveform: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:64 / 2:65 and CC86 Mod 1 Enable, Type, Rate: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:72 / 2:73 and CC89 / CC90 Mod 2 Enable, Type, Amount, Rate: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:88 and CC93 / CC94 / CC95 Delay Enable, Dry/Wet, Tempo, Feedback: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:89 / 2:91 / 2:92 and CC29 Delay Analog, Ping-pong, Filter, Global: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:80 / 2:81 and CC101-104 / CC107 Amp/EQ Enable, Type, Drive, Bass, Mid, Treble, Mid Freq: not received; engine has no dispatch and panel moves are not transmitted
- p.69 CC110 Rotary Drive: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:104-106 and CC113 / CC30 Reverb Enable, Bright, Type, Amount, Global: not received; engine has no dispatch and panel moves are not transmitted
- p.69 NRPN 2:96 / 2:97 and CC28 Compressor Enable, Fast, Global: not received; engine has no dispatch and panel moves are not transmitted

**Partial (5)**

- p.66 Outputs 1&2 and 3&4 as stereo line outputs: plugin only; standalone app renders outputs 1-2
- p.66 USB MIDI and DIN MIDI active simultaneously: standalone listens to one chosen input port at a time
- p.68 NRPN package CC99, CC98, CC6, CC38 carries colon-numbered parameters (MSB 0 unless stated): registers decoded only; no parameter map, none transmitted
- p.68 CC16-24 Organ Preset / Drawbars 1-9: drives Organ layer A only; not transmitted
- p.69 CC87 Mod 1 Pump Pedal: PED pump needs opt-in switch (PR #1792); not transmitted

## Implications

- The engine is ahead of the app: wiring controls closes more rows than new DSP.
- MIDI output and CC reception are the largest gaps outside the screen.

## Follow-ups

- Keep `docs/manual-features.tsv` current in every PR that changes a behaviour.
- Re-check the `tested` rows' coverage, starting with the chapters being worked on.
- Re-run when a manual newer than Edition N appears.
