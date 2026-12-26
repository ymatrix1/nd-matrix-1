# GUI audit: every control of the standalone app and plugin editor

Checked: 2026-12-24, `origin/main` 6d5b8392.

Sources: `crates/nord-gui/src/modern_ui/`, `crates/nord-plugin/src/editor/`, the Nord Stage 4 manual page numbers quoted in the rows, `docs/specs/visual-style-and-panel.md`, `docs/gui-testing.md`.

Question: does every control act, reach the engine or setting it names, show its state back, persist where it should, and lay out without clipping?

## Method

| Code | Meaning |
|---|---|
| H | Headless drive of the real `render_modern_ui`: clicks and drags by painted label, `AudioCommand`s drained and applied to a `Stage4Engine` |
| S | Real release binary under Xvfb, screenshot inspected |
| P | Headless sweep of the plugin `draw_editor`: record parameter writes, rebuild a fresh editor, compare |
| B | As H, with a synthetic two-program `.ns4b` |
| C / code | Code reading only, not run |

The audit drivers were temporary and are not committed. Each fix PR adds its own regression test, which is the reproducible evidence for that defect. Rows without a fix PR rest on this run only.

## Not tested

- Real MIDI ports, audio devices (no sound was heard), DAW hosts.
- Native file dialogs, system clipboard, OS drag hover.
- Real `.ns4b` banks, firmware files, piano or sample libraries.
- The App updates buttons and release check (`src/update/`, owned by another session).

## Fix PRs

All six merged on 2026-12-24. The tables below record `main` 6d5b8392, before any of them; review added a few more fixes in the same PRs.

| PR | Area | Not fixed there |
|---|---|---|
| #1509 | Effects bay | Delay time, tap and filter, amp model, EQ mid frequency, Synth B/C effect focus |
| #1515 | Top bar, ribbon, footer | + New, Scene II layer LEDs, zone rail, light theme contrast, wizard height |
| #1516 | Show-back after program load (Organ, Piano, Synth) | Amp envelope range and unit (C, D9) |
| #1519 | Preset browser and Save modal | User preset contents (F, D1) |
| #1507 | Settings and persistence | Organize and other unported actions read "Not available yet" |
| #1510 | Plugin editor read-back | Synth filter type, octave, Detune, mod envelope (no host parameter), PED, Init chips, morph CLEAR |

## Most serious defects

| # | Defect | Area |
|---|---|---|
| 1 | Mod, EQ, Delay and Reverb knobs write all seven effect chains whichever tab is selected | D |
| 2 | Knobs and many chips keep old values after a program load; the next touch sends the stale value | B, C, D |
| 3 | Panic does nothing inside the app with Local Control Off | A |
| 4 | Panic and Settings are off screen at narrow widths or large text | A |
| 5 | No Settings menu value survives a restart; Memory Protect, Reset All and Organize do nothing | E |
| 6 | User presets store only organ A drawbars, synth cutoff and resonance | F |
| 7 | Many plugin editor controls write nothing or are not read back on reopen | F |

## A. Top bar, ribbon, footer, shortcuts, layout

| Control | Expected | Result | How |
|---|---|---|---|
| Prev / Next program | step loaded bank | works without a bank (toast, opens browser); stepping with a real bank not verified | H |
| Preset pill | open browser, show slot and name | works | H |
| Star | toggle favorite, persisted | works | H |
| + New | init program (sound and panel) | **broken**: only renames; no command, sound unchanged | H |
| Save | open save modal | works (modal itself: other area) | H |
| Undo | engine undo | works (sends Undo; toasts even with nothing to undo) | H |
| BPM drag | set master clock, follow program | works | H |
| TAP | 4 taps set tempo | works | H + unit test |
| PED | pedal tap toggle | works (command sent) | H |
| Auto / Inline / 2x2 / Tabs | switch layout, persisted | switching works; **Auto picks Inline at 1680..2119 px and cuts the Effects bay** | H, S d-1920-inline, d-1600-s085 |
| A- / A+ / % | UI scale, persisted | works | H |
| Master knob | master volume | works (not persisted, like a hardware knob) | H |
| Stereo meter | output level | not verified (no audio device) | - |
| Setup / Ready | open wizard | works | H |
| Theme toggle | dark / light | works; light has contrast defects | H, S l-1600 |
| Gear | open settings | works | H |
| Panic "!" | release everything (manual p.40) | **broken**: silent no-op internally with Local Control Off; CC123 ch1 only (misses other channels, KB Hold latches) | H (peak 0.116 after button vs 0.001 after `engine.panic()`) |
| Right block / top bar at narrow widths | all controls reachable | **broken**: at 900x700 Panic and gear off screen; 720x520 loses knob, Setup, theme, gear, Panic, A-/A+, layout switcher; 1280x720 at 140 % loses gear and Panic | H positions, S d-900, d-720, d-1280-s14 |
| Banner Open Quick Setup / X | open wizard / dismiss | works (text runs under button at 720 px) | H, S |
| Morph Mod Wheel / Aftertouch pills | arm assign source | highlight works | H |
| Morph Ctrl Pedal pill | arm; bar shows pedal level | **broken**: level hardcoded 0.45, always lit | C mod.rs ribbon loop, S |
| CLEAR | clear morph | works for armed source; silent no-op when none armed | H |
| LIVE | Live mode | missing (disabled, OQ66) | H |
| Scene I / II | switch scene; layer LEDs follow | engine switches; **layer on/off buttons keep showing Scene I** | H (m1=0000101, m2=0010000, UI unchanged) |
| Split chip | toggle split | works; no Split screen to set points although tooltip refers to one (missing) | H, C |
| Transpose - / + | global transpose +-6 | works; **program's stored transpose is applied but chip shows +0 st** | H, C settings.rs:194 |
| Status line "Ready / Note n" | mouse note | works | C |
| Hide / Show keys | collapse footer, computer keyboard still plays | works; state not persisted | H |
| Wheels / XY Pad switch | mode | works; not persisted | H |
| +-2 / 7 / 12 | synth PSTICK range of focused layer | works | H |
| Pitch wheel drag | bend, springs back | works | H |
| Mod wheel | CC1, holds | works; external MIDI CC1 not shown back (missing) | H |
| AT wheel | aftertouch, springs back | works | H |
| XY pad drag | pitch + mod, pitch springs back | works | H |
| XY pad click | pitch springs back | **broken**: bend stays (+0.84) | H |
| Zone rail | shows split zones | **broken/misleading**: always 4 equal zones, ignores split points; footer "Zones: 4 (C3/C4/C5)" is static | H, C footer.rs |
| Keybed click / glissando | note on/off with velocity | works (C2..C6) | H |
| Ctrl+K, Ctrl+S, Ctrl +/-/0, Esc | as documented | works | H |
| Computer keyboard A.., Z/X, C/V, Space, overlay release | play | works | H |
| Computer keyboard on/off, octave, velocity indicator | docs/gui-testing.md "Computer keyboard" group | **missing** in Modern UI | C |
| Toasts | show 2.4 s | works | H |
| First-run wizard at min window 720x520 + 140 % | fits / scrolls | **broken**: taller than window, no scroll; footer buttons off screen; Esc is ignored without firmware | S d-720 (wizard run; 720x520 scale 1.4) |
| Plugin editor, real MIDI, audio device, DAW hosts | - | not verified | - |

### Defects and minimal fixes

1. Panic (`modern_ui/mod.rs`, right_block "!"): sends `send_keyboard_midi(CC123, ch 0)`, gated by Local Control (`nord-core/src/engine/midi_out.rs:46`). Fix: `audio.send_command(AudioCommand::Program(ProgramEdit::Panic))`, and release UI holds (`computer_kb.release_all`, `mouse_held_note`, pitch stick).
2. Narrow top bar (`modern_ui/mod.rs`, `render_top_bar`, `rem_w` logic at end): the grouped Frames do not wrap, widening `max_rect`, so the right block aligns off screen. Fix: compare against `ui.clip_rect().right()` / screen width and put groups on wrapped rows with explicit `end_row()` when they do not fit.
3. Auto layout (`modern_ui/state.rs:24`): Inline threshold 1680 but inline needs `min_width(2120)` (`mod.rs` Inline arm). Fix: threshold 2140.
4. XY pad click (`footer.rs` `render_xy_pad`): only `drag_stopped` recentres. Fix: also recentre when `resp.clicked()` (after release).
5. + New (`modern_ui/mod.rs` "+ New"): load a real init program (`state.apply_program` + `AudioCommand::LoadProgram`) as the library drawer does (D78), or remove the "Initialized blank preset" claim. Browser "+ New" likely same (other area).
6. Ctrl Pedal pill (`mod.rs` render_morph_ribbon): replace `0.45_f32` with `0.0` (or a real pedal value).
7. Scene II LEDs (`mod.rs` Scene buttons): only `LayerScene2` is sent; `state.*_active` still mirror scene 1 mask (`panel/state.rs:286-`). Needs per-scene enable mirror; medium size.
8. Transpose chip (`mod.rs` render_morph_ribbon): show `loaded_program.global.transpose` (when enabled) added to `modern.transpose`, or mark it.
9. Zone rail (`footer.rs` `render_zone_rail`): derive zones from `state.program_ui.split` points; drop the static "Zones: 4 (...)" text.
10. Missing: computer keyboard toggle / octave / velocity readout; Split point editor (tooltip text); LIVE (OQ66); external mod wheel display.
11. Light theme (cross-area): "Piano Library Not Loaded" title nearly invisible; "Quick Setup" and wizard "Rescan" stay dark.
12. Wizard (`overlays/setup.rs`): wrap in a vertical ScrollArea capped to screen height. (Other area may own it.)
13. Minor: VIB/CHOR label overlaps chip "A" at 900 px 2x2; ribbon CLEAR overlaps LIVE at 720 px.

## B. Organ and Piano

| Control | Expected | Result | How |
|---|---|---|---|
| Organ / Piano section power | section off; on returns layer A | works | H |
| Layer A/B select letters | focus only, no on/off | works | H |
| Layer A/B power, level faders | layer on/off, level | works (send and engine) | H |
| Organ MODEL chips (6) | focused layer model | works; header label reads "Pipe1 Classic", B3 Bass reads "B3 Classic" (cosmetic) | H |
| Rotary Slow / Fast / Stop, Close, Drive | rotary state | works | H |
| Drawbars 1-9, Preset mode | focused layer preset | works | H |
| Drawbars in Live mode, Preset / Live chips | live positions, mode | works | H |
| Sync | copy live into preset, show it | **broken**: engine copies, GUI keeps old preset drawbars | H |
| VIB/CHOR V1-C3, A, B | focused type; per-layer on | works | H |
| Percussion On / 3rd / Fast / Soft / Poly | layer percussion; poly both | works | H |
| Organ octave -/+ | focused layer | works | H |
| Organ Sus / PB | focused layer SUSTPED / PSTICK | **broken**: always layer 0, so Organ B unreachable; Sus lit at startup while engine is off | H |
| Organ Aux, KB zones 1-4 | focused layer | send works; **shown state broken** after program load | H |
| Zones with split off | LEDs dark | a click still changes the hidden set (minor, by design per `kb_zone::shown`) | H |
| Organ / Piano S (solo) | only that section; off restores layer A of others | works | H |
| Organ / Piano FX chip | FX focus to section | works | H |
| Organ Init | reset engine and shown state | **broken** shown state: fader, Live, Close, Poly, Rotary speed, layer power, Sus/PB, zones, layer B view stay old | H |
| Sound pill (preset field) | opens browser with section scope | works (Organ); Piano not verified | H |
| Piano CATEGORY (6), TIMBRE (6), KB TOUCH (3) | focused layer | works | H |
| Piano DYN COMP, UNI, Soft Rel | focused layer | send works; **shown state broken** at startup and after load | H |
| String Res, Pedal Noise | focused layer | **broken**: always Piano A, one shared flag | H |
| Piano octave -/+ | focused layer | send works; **shown state broken** after load (layer A) | H |
| Piano Sus / PB | both piano layers | works on click; stale after load, click overwrites all four flags | H |
| Piano Aux, zones | focused layer | as organ: stale after load | H |
| Piano Init | reset engine and shown state | **broken**: String Res, Pedal Noise, level, Sus stay old | H |
| "Load .ns4b Bank..." / "Quick Setup" empty state | open settings / wizard | not verified by click (rendered, S) | S |
| Scene I/II vs layer power LEDs | LEDs follow the scene | **broken**: engine swaps layers, bays do not change | H (`telemetry().layer_active`) |
| Panic | notes off, controls unchanged | works (CC 123 only) | H |
| MIDI CC / pedal edits shown in bays | follow engine | **missing** by code: no modern bay reads telemetry; not driven | code |
| Layout 1600x950, 1280x720, light theme | no clip or overlap | works in both bays (below-fold content scrolls) | S |
| Layout at text size 140%, 1280x720 | usable | bays wrap fine; **top bar clips** gear and panic off the right edge (not area B) | S |

### Defects (paths under `crates/nord-gui/src/`)

1. **Program load leaves shown values stale.** `modern_ui/program_mirror.rs:83-99` only copies piano cat/timbre/touch for layer A. Not mirrored: `state.piano_octave` (only written by `layer_views.rs:139` and `panel/piano_logic.rs:195`), `modern.piano_soft_rel / piano_dyn_comp / piano_unison`, `modern.organ_sus / organ_pb / piano_sus / piano_pb`, `modern.kb` zones and aux. Measured after load: engine octave 1, unison 2, dyn 3, soft rel off; GUI 0, 0, 1, on. The next Sus/PB/zone click resends every stale flag and overwrites the program. Same for Piano presets (`panel/preset_sync.rs:40-61`, `program_mirror.rs:54`). Fix: in `mirror_program_load` store all of `a` (`a.store(state, self)`), set zones with `kb` from `prog.global.kb_zone` (`nord_core::engine::zone_leds`), aux, and sustped/pstick from the decoded program.
2. **String Res / Pedal Noise ignore the layer.** `modern_ui/bays/piano.rs:284` sends `SetPianoAcoustics`; `audio/apply.rs:80` writes `piano_a` only. With B focused, the click changed A; B never changes. After a load with B on, the chips also show B's values (`panel/piano_mirror.rs:21-28`) while clicks hit A. Fix: per-layer `PianoEdit::Acoustics { layer, .. }` and keep the two flags in `PianoView`. The plugin mapping in `nord-plugin/src/editor/map_area.rs` needs the same layer.
3. **Organ SUSTPED / PSTICK hard-coded to layer 0.** `modern_ui/bays/organ.rs:199,203`. Fix: `layer: focus`, store two flags (or a field in `OrganView`).
4. **GUI defaults differ from engine at startup.** `modern_ui/state.rs:300,304,305`: `organ_sus: true` (engine false), `piano_soft_rel: true` (engine false), `piano_dyn_comp: 1` (engine 0); layer B view same. Fix the GUI defaults to the engine values (no DSP default change).
5. **Sync does not update the shown preset.** `modern_ui/bays/organ.rs:314`. Fix: also set `ovs[0].drawbars` and `ovs[1].drawbars` to `state.organ_ui.live_bars`.
6. **Layer Init shows old values.** `organ.rs:95` resets only `OrganView` (not level, section flags, rotary, close, poly, Live, sus/pb, zones); `piano.rs:64` resets only `PianoView` (not string res, pedal noise, level, sus/pb, zones). Engine resets level to 0.8 and organ A on, B off. Fix: one shared `after_layer_init(section, layer, state, modern)` that resets those to the Init values.
7. **Scene I/II not reflected.** `modern_ui/mod.rs:1117` only sends `LayerScene2`; `state.*_active` stays. Fix: show telemetry `layer_active` in the bays, or swap a stored scene mask into `state.*_active` on click.

## C. Synth

| Control | Expected | Result | How checked |
|---|---|---|---|
| Section power | toggles Synth layers | works; off then on restores only layer A (B/C stay off) | click, `SetLayerActive(4..6)` |
| Layer letters A/B/C | focus layer | works | click, focus + edit targets |
| Layer power A/B/C | toggle layer | works | click, `SetLayerActive` |
| Layer faders A/B/C | set level | works; stale after Init (D3) | drag, `SetSynth{,B,C}Level` |
| Preset field | open browser, Synth scope | opens; label is a placeholder (D8) | click |
| Hold | KB Hold | works (all layers) | click, `KbHold` |
| S (solo) | solo section | works; un-solo brings layer A of others back | click |
| Init | Layer Init of focused layer | engine resets; UI shows other values (D2, D3) | click, engine vs UI |
| FX | focus Synth FX | works (UI only) | click |
| Scope | shows focused layer | broken for waveform on B/C and after Init (D8) | code synth.rs:233, run |
| Osc mode Analog/Wavetbl/FM/Sample | set mode | works on A, B, C | click, `OscMode` |
| Detune | super saw detune | edit works; not shown back after load (D4) | drag |
| Drive | filter drive | edit works; stale after load (D1) | drag |
| Vib select (4) | vibrato source | works; default shows Wheel, engine Off (D2) | click options |
| Prio select (3) | note priority | works | click options |
| LP12/LP24/Ladder/BP/HP | filter type | works on A, B, C | click |
| Cutoff, Res | filter | edit works; stale after load (D1) | drag |
| Osc Env | osc env amount | edit works; default 18% vs engine 0 (D2) | drag |
| Amp A/D/R | amp envelope | edit works; broken display and range (D1, D9) | drag |
| Mod A/D | osc env A/D | edit works; default differs (D2) | drag |
| LFO Tri/Saw/Sqr/S&H, Flt/Osc/Ctrl | shape, destination | work | click |
| LFO Sync, Env->Pitch | toggles | work; Sync lit by default, engine off (D2) | click |
| LFO Rate, Amt | LFO | work; default 42% / 22% vs engine 3.5 Hz / 0 (D2) | drag |
| Arp Run | run arpeggiator | partly: direction lost (D7) | click after Down program |
| KB Sync, Mst Clk, 1-4 Oct | arp options | work; lit state at start differs from engine (D2) | click |
| Pattern preset -/+ | preset dial | works | click |
| Pattern cells | cycle E/q/Q/. | works (E to q seen; full cycle covered by existing unit test) | click |
| KB zones 1-4 | zone LEDs | sends; no visible change without Split; also resends Sus/PB (D6) | click |
| Sus, PB, Aux | routing | work; not mirrored from program (D6) | click |
| Octave -/+ | focused layer octave | A works; B/C show and write A's value (D5) | click |
| Panic (effect on Synth) | silence held / latched notes | works (note released, Hold stays on) | render after click |
| Scene I/II (effect on layer LEDs) | LEDs follow scene | not verified; code only toggles `scene_ii` (mod.rs:1115), never updates layer flags | code |
| Waveform / category / wave select | manual p.28-31 | missing | grep + screen |
| OSC CTRL (Shape), Pitch, FM/Sample options | p.28-31 | missing | same |
| Filter env A/D/R, amount, velocity; KB track; filter off | p.32-33 | missing | same |
| Voice Poly/Mono/Legato, Glide, Unison | p.33-34 | missing | same |
| Amp velocity, LFO clock division | p.32, p.35 | missing | same |
| Arp Rate, Direction, Arp/Poly/Gate mode, Zig Zag, gate env, pattern off/length/accent/pan | p.36-37 | missing | same |

The engine already has a `SynthParam` variant for each missing item (`audio/edits/synth/param.rs`).

### Defects

**D1. Knobs keep old values after a program load (high; whole GUI, not only Synth).** After a load engine A had cutoff 1000, A/D/R 1.5/3.0/3.5 s; UI still 2400, 0.01/0.35/0.25; the next nudge sends the stale value (Amp D 3.0 s became 0.37 s). Cause: `sync_knobs_on_program_load` defaults false (`panel/state.rs:236`, used at `:380` and `program_mirror.rs:93`) and nothing in the GUI sets it. It was meant to mimic physical pots. Fix: true for the Modern UI (set where `main.rs:206` / plugin editor build the state). Owner-visible behaviour change, needs an owner decision; plugin not checked.

**D2. Fresh UI (and UI after Init) does not match the engine.** UI / engine: detune .35/.30, attack .01/.005 s, decay .35/.30, Osc Env 18%/0, Mod A .08/.005, Mod D .5/.3, LFO rate 8.4/3.5 Hz, LFO amt .22/0, LFO Sync on/off, KB Sync on/off, Mst Clk on/off, range 2/1 oct, Vib Wheel/Off. Cause: literals in `synth_tabs.rs:97` (`SynthTabs::default`), `state.rs` `ModernUiState::new`, `panel/state.rs:206-209`. Fix: UI-only, take these from `SynthLayer::new` values (no DSP default change).

**D3. Init leaves level, waveform, octave stale.** After Init engine level .8 / wave Saw, UI fader .3 and scope "SuperSaw". `bays/synth.rs:121`, `bays/mod.rs` `init_chip`. Fix: also reset that layer's level (0.8), octave (0) and waveform in panel state.

**D4. Detune never follows a program.** `synth_view.rs` `from_decoded` keeps the old value and `apply_program` does not set `synth_detune`, although `SynthLayerDecoded::detune` exists and the engine plays it (engine .077, UI .35). Fix: mirror the engine's mapping of the stored detune.

**D5. Octave is one value for all three layers.** `bays/synth.rs:198` passes `state.synth_octave` whatever layer has focus. A at -1, focus B: shows -1 (B is 0), "-" sends B = -2. Also never set from a program (engine +1, UI +0). Fix: add `octave` to `SynthView` (from `l.octave`), and set A's in `apply_program`.

**D6. Zone / Sus / PB / Aux click resends all four.** `bays/synth.rs:212-227`: a zone click also sends `Sustped` and `Pstick` for all three layers from GUI values that program loads never update (`program_mirror.rs` sets none of sus, pb, zones, aux). Loaded per-layer settings get overwritten. Fix: send only what changed; mirror them on load.

**D7. Run changes the arp direction to Up.** `bays/synth.rs:702-706` sends `ArpMode::Up` or `Off`. Loaded Down, Run twice gives Up. Fix: keep the layer's mode in `SynthTabs` and restore it.

**D8. Header and scope text wrong.** `bays/synth.rs:112-115` shows "Analog Warm Saw" for any program without a sample (also FM, wavetable). `:233` uses `state.synth_waveform` (layer A) for B and C. Fix: build both from the focused layer's mode and waveform.

**D9. Amp A/D/R are seconds shown as %, knob range 0..1.** `bays/synth.rs:484-536`; loads clamp to 2/4/4 s (`panel/state.rs:384-386`), so any touch cuts a long envelope to 1 s or less. Mod A/D clamp at 1 s too (`synth_tabs.rs:from_decoded`). Fix: ranges 0..2 / 0..4 s with an "s" readout (needs D1 to matter).

**D10. Edited marker not set** by Vib, Prio, LFO shape/dest/Sync, Env->Pitch, all Arp and pattern controls, Hold (`bays/synth.rs`, no `modern.dirty = true`; marker at `mod.rs:422`). Code read. Fix: set it.

Minor: section power off/on forgets B and C (open PR #1427 changes this area); zone buttons change hidden state without a Split.

Outside area C (one line each): setup wizard marks Audio Output "OK" (green) while showing "Failed to get output config"; Organ/Piano may share D5 and D6 (strip values not set on load); not checked.

## D. Effects

| Control | Expected | Result | How checked |
|---|---|---|---|
| Power (header) | bypass all racks, restore | works (7/7 chains) | H |
| Power off: other controls | greyed, not editable (code comment) | broken: greyed but DELAY/Mix still send edits | H |
| Tabs Pno/Org/Syn/Glb highlight + FX chips of other bays | select layer | works (highlight, chips sync focus, leaving Grp/Glb ends mode) | H |
| Tabs: scope of Mod1/Mod2/EQ/Delay on+Fdbk+Mix/Reverb type+Mix | edit selected layer | **broken**: always writes all 7 chains | H, every tab |
| Tabs: scope of PP/Ana/Fast/Bright/Chor/Comp Amt | per layer | works (slot 0/1/3) | H |
| Tabs: displayed values | show that layer | **broken**: never change on tab switch | H |
| Glb / Grp P / Grp S | GLOBAL / GROUP on, off on 2nd press or leave | works for engine sharing flags (audible effect moot for knobs that write all chains anyway) | H |
| Pno layer B / Synth B, C focus | edit that layer | Piano B only via second press of Piano FX chip (B active), no on-screen indicator; Synth B/C **missing** | code + H |
| Mod 1 type list | 6 types + off | types work (all layers); **no Off**; shows "-" when off | H (Wah, Pump) |
| Mod 1 Rate / Amt | rate, amount | send, all chains; type Off so inaudible until type picked; LED lit while off | H |
| Mod 2 type list | 6 types + off | works (Spin); **no Off**; default shows "Chorus" + lit LED while engine is Off | H |
| Mod 2 Rate / Amt | rate, amount | send, all chains (first turn silently switches Chorus on everywhere) | H |
| DELAY | on/off | works, all chains | H |
| PP | ping-pong | works per slot but **lit at startup while engine off** (first click sends off) | H |
| Ana | analog | works per slot | H |
| Fdbk / Mix | feedback, mix | works, all chains; double-click reset works | H |
| Delay time / tap / MST CLK / filter / feedback FX | manual controls, engine has FxEdit | **missing** | code |
| Low / Mid / High / Drv | EQ, drive | works, all chains. Readouts fine. Amp/EQ LED hardwired on | H + code |
| Amp model / cabinet / TO ROTARY / mid freq / filter res | manual | **missing** | code |
| Comp Amt | compressor amount (per layer) | **broken**: per-layer comp_enabled never set, so layer compressor stays off; only master bus amount changes. Double-click reset works | H |
| Comp on/off | manual | **missing** | code |
| Comp Fast | fast release | flag reaches slot; no audible effect while comp off | H |
| GR meter | actual gain reduction | **broken (fake)**: draws knob x 12 dB; -3.0 dB at idle | H + widgets.rs:1204 |
| Reverb Spring..Cath | select type | works, all chains; no way to switch reverb off | H |
| Reverb Mix / Bright / Chor | mix, colour, variation | work (Mix all chains; Bright/Chor per slot). DARK **missing** | H + code |
| Show-back after program load | knobs/LEDs follow program | **broken**: only delay_on, mod types, reverb type (of the focused section) and chips follow; all knobs stay stale | H |
| First knob turn after a load | edits one parameter | **broken, severe**: stale values incl. enabled/type overwrite all layers (Organ delay switched off, Piano reverb set Off) | H |
| Show-back after Scene I/II | n/a (no per-scene FX control) | not verified | - |
| Panic | notes off, FX UI unchanged | works | H |
| Morph ring on FX knobs | assign morph | not verified | - |
| Persist across restart / project reload | program state | not verified (standalone prefs hold no FX; plugin is host params) | - |

### Defects and root causes

1. Tabs do not scope most knobs. modern_ui/bays/effects.rs sends layer-less SetFxMod1/Mod2/Eq/Delay/Reverb; audio/apply.rs:100-147 loops over every chain (plugin: nord-plugin/src/editor/map_fx_legacy.rs does the same per slot).
2. No show-back per layer / after load: bay binds to single globals in panel/state.rs:94-110; state.apply_program (state.rs:374-420) copies only the focused section, knobs behind `sync_knobs_on_program_load` (state.rs:381) which nothing ever sets true; fx_ui.chains is never filled from a program.
   Fix for 1+2 (one PR): bind bay to `state.fx_ui.chains[modern_fx_slot(..)]`, add `ChainUi::from_decoded(&FxDecoded)` filled for all 6 slots in apply_program, send edits through `fx_ui.after_edit(slot, unit)` (FxEdit per slot, honours GROUP/GLOBAL, already mapped by the plugin). This also gives real ON states for Mod/Reverb/Comp/Amp. Uses existing FxEdit; audio/edits/fx.rs (open PR #1467) need not change. Failing test: load program with organ delay, turn Mix on Pno tab, assert organ chain untouched.
3. Comp Amt never enables the compressor: effects.rs:497-515 (no CompEnabled). Fix: add a COMP on chip (FxFlag::CompEnabled); stop also writing master_bus via SetMasterComp (DSP-default-neutral, but confirm intent).
4. GR meter fake: effects.rs:516 passes the knob value to gain_reduction_meter. Fix: remove the meter/number, or feed real GR from telemetry (needs engine change).
5. PP default lit: modern_ui/state.rs:331 `fx_dly_pp: true`; engine/ChainUi default false. Fix: false. Tiny, independent.
6. Mod2 default "Chorus"/LED vs engine Off: panel/state.rs:221-223; LEDs use amount>0.01 (effects.rs led_dot) instead of type != Off. Fix: default Off, add "Off" entry to MOD1_OPTS/MOD2_OPTS, LED = type != Off (reverb LED: model != Off; Amp/EQ LED: non-neutral).
7. Reverb cannot be turned off; DARK absent: effects.rs:~600-650. Fix: clicking the active room chip toggles Off (keep model for re-on).
8. Controls enabled while rack off: effects.rs ui.scope uses only multiply_opacity; use `ui.add_enabled_ui(racks_on)` (or fix comment if intentional).
9. Missing controls (delay time/tap/filter/FX, amp model/cabinet, mid freq, res, Synth B/C focus): feature work, not a small fix.

## E. Settings, setup wizard, drag and drop, persistence

### Table

| Control | Expected | Result | How checked |
|---|---|---|---|
| Settings open (gear), X, Esc, backdrop click | open/close | works | driver |
| Tab buttons (10) | switch page | works | driver, Xvfb |
| Guided Setup... | closes Settings, opens wizard | works | driver |
| Library: Firmware Select File... | native picker | not verified | no desktop portal |
| Library: firmware path field, Load | loads OS file, shows status | works for bad path (message); good path not verified | driver |
| Library: Paste buttons | paste clipboard path | not verified | no clipboard |
| Library: Bank path, Load Bank | open bank | works for bad path (toast); real .ns4b not verified | driver |
| Library: + Add / Merge, remove bank X | merge/remove | not verified | needs real bank/picker (code read) |
| Library: Auto-load toggle | persisted | works (persisted on close) | driver snapshot/apply |
| Audio: device, Rescan, buffer, meter Reset | select device/buffer | not verified (no audio device); UI renders | Xvfb |
| Audio: device/buffer persistence | survive restart | works by code (main.rs on_exit, persist.rs) | code |
| System: App updates | | owned by another session | |
| System: UI scale slider, Reset | rescale | renders; commit-on-release code reviewed; persisted | Xvfb, code |
| System: Theme Dark/Light | toggle, persisted | works | driver |
| System: shortcuts help | info | works | Xvfb |
| Memory Protect | blocks STORE | broken (value never reaches the store gate) | driver: program_ui memory_protect stays true after toggle |
| Global Transpose, Fine Tune | engine setting | works live (transpose verified in engine); broken across restart | driver |
| LED Intensity | panel LEDs | missing effect (nothing to dim) | inventory, UiOnly |
| Reset All Settings (Run) | defaults after confirm | broken: sends only `system.5.reset_all None`, nothing resets, no confirm | driver (transpose stays 6) |
| Version / HW | shows OS/HW version | missing (dropdown with no information) | driver, code |
| Sound p1..p11 | engine settings | works live (all 11 `apply` = true; float drag and enum select verified through UI); broken across restart | driver |
| Output routing p1..p5 | engine routing | works live (apply = true); lost on restart; audible routing not verified | driver |
| Show physical outputs (Run) | display outputs | broken (no-op) | inventory |
| Pedal p1..p6 bound items (Func, Gain, sustain type, L/M/R, rotor, Sw A/B) | engine pedals | works live (apply = true); lost on restart; real pedals not verified | driver |
| Pedal jack "Type" items (ctrl, swell, rotor, foot) | electrical type | no effect by design (UiOnly), shown as normal controls | inventory |
| Pedal p7 / MIDI p10 "Focus" (Run) | overview shortcut | broken (no-op) | inventory |
| MIDI input port, Rescan | choose port | not verified (no ALSA seq; "MIDI unavailable" shown) ; selection not persisted | Xvfb, persist.rs |
| MIDI p1..p9 (local control, channels, sect on, CC/PC modes, transpose at) | engine | works live (apply = true); lost on restart; 0 channel shown as "0" not "Off" | driver, Xvfb |
| Aux KB p1..p3 | engine | works live; lost on restart | driver |
| Extern p1..p13 | engine | works live; lost on restart; bank -1 shown as "-1" not "Off"; MIDI out not verified | driver |
| Organize: Program location, Swap, Move, Ok, Undo | reorganize programs | broken (all no-op, no message) | driver: each Run sends `organize.* None`, engine apply=false |
| Organize: Preset location/section, Swap, Move, Ok, Undo | reorganize presets | broken (same) | driver |
| Wizard: auto open without firmware | | works | Xvfb first launch |
| Wizard: Esc / backdrop without firmware | stays | works | driver |
| Wizard: Start Playing | disabled without firmware | works (disabled); enabled path not verified | driver |
| Wizard: fw/bank path + Load | load | bad path messages work; good files not verified | driver |
| Wizard: Explore UI without Audio | | works as "close"; label wrong (audio is not turned off) | driver, code |
| Wizard: step 3 audio card | done only if audio works | broken: green "OK" while showing "Failed to get output config" | Xvfb `s-wizard.png` |
| Drop .ns4p/.ns4b/.exe/.npno/.nsmp4 | load or error toast | works with junk files (error toasts); real files not verified | driver |
| Drop unsupported (.txt/.ns4y/.ns4o) | some feedback | missing (silently ignored) | driver |
| Drop hint while hovering | overlay | not verified (no OS drag under Xvfb) | |
| Firmware options bar (docs/gui-testing.md "The bar") | dropdowns/checkboxes for every FirmwareOptions field | missing: `FirmwarePanelState` has no UI, only CLI flags + window title | code (firmware_panel/mod.rs:108-126) |

### Persistence across restart (standalone)

Saved: layout, UI scale, theme, window size/pos, firmware path, bank paths, auto-load, last program, audio device and buffer, favorites, user presets.
Not saved: every Settings menu value (System, Sound, Output, Pedal, MIDI, Aux KB, Extern), MIDI input port, keybed hidden state, setup banner dismissal (driver: menu_values=0, keybed_collapsed=false, banner_dismissed=false after snapshot+apply). The hardware keeps menu settings across power cycles. Master level and XY pad mode are also absent from `ModernUiPrefs` (code).

### Defects, root cause, proposed fix

1. Menu settings lost on restart (and engine back at defaults). `modern_ui/persist.rs:25` `ModernUiPrefs` has no menu field; `state.rs:218` `menu_values` is in-memory only. Fix: add `#[serde(default)] menu: BTreeMap<String, MenuValue-as-serde>` to prefs, fill in snapshot/apply (map ids back through `nord_panel::menus` items so unknown ids are dropped), add to `take_changed!` in shared_prefs.rs, and at app start send one `SettingsEdit` per restored Bound item (skip in plugin: host owns params). Test: snapshot/apply round trip.
2. Dialog does not show engine/host values (plugin; code only, not run). `settings.rs` `render_panel_menu_items` reads `modern.menu_values` with `or_insert(item.default)`, while `nord-plugin/src/editor/readback.rs:200` syncs host params into `state.program_ui.menu`. Reopening the editor or host automation shows defaults. Fix: make `state.program_ui.menu` (MenuUi) the single store: pass `state` into `render_settings_drawer`, use `menu.value(item)` / `menu.set(id, val)`, delete `menu_values`. This also fixes 3.
3. Memory Protect dead: `panel/bay_program/menu_actions.rs` `store_blocked` reads `program_ui.menu.memory_protect()`. Fixed by 2 (note the modern Save modal saves user presets and never asks; decide whether it should).
4. Reset All, Organize (both pages), Show outputs, Focus: `settings.rs` ItemKind::Action sends `SettingsEdit` with `Value::None` for any action; nothing handles it (`audio/edits/settings/mod.rs` returns false). Smallest fix: for Reset All call `MenuUi::reset_all()` behind a second-click confirm and send the Bound defaults; do not render Organize tab / UiOnly actions and location ints (or disable with "not available") until the flows are ported. Also hide Version/HW or show the real version string. Test: click Run, assert engine transpose 0.
5. Settings window wider than its header on the Library tab (screenshot, `d` run): header/separator stop ~24 px short and the two cards have unequal widths. Cause: the Sound Bank card content exceeds `content_w - 36` (`settings.rs` `path_input_row` field width `available - 144` plus spacing) and widens the fixed window. Fix: reserve 154 px (or set the card width before laying the row).
6. `row_divider` is hard-coded white alpha 14 (`settings.rs` `row_divider`), invisible in light theme. Use `theme::border_subtle()`.
7. Light theme: "Rescan" button is a near-black fill (`audio/audio_devices.rs` show_selector button, screenshot); amber error text, cyan accents and meter text are very low contrast. Fix Rescan with `theme::bg_surface_2()`.
8. Wizard audio card always done: `overlays/setup.rs` `step_card(ui, "3", true, ...)`. Fix: pass `devs.snapshot().error.is_none()` (plugin: true).
9. "Explore UI without Audio" mislabel: `setup.rs` only sets `open=false`. Fix: rename "Skip for now".
10. Menu values unformatted: modern dialog ignores `panel/bay_program/menu_labels.rs::special_value` (dB, semitones, Hz), and channel 0 / bank -1 should read Off. Fix: DragValue `custom_formatter` using `special_value` plus Off.
11. Unsupported dropped files silently ignored: `modern_ui/drop.rs` `_ => {}`. Fix: toast "Unsupported file type".
12. MIDI input port not persisted: add `midi_port: Option<String>` to prefs; select it in main.rs after `apply`.
13. docs/gui-testing.md still documents a firmware options bar that does not exist in the Modern UI. Update the doc or restore the bar.

### Seen outside area E (for the top bar / ribbon owner)

At 720x520 (the app's minimum size) the top bar wraps but the second row is clipped, so Settings, theme and Setup buttons are unreachable; ribbon CLEAR overlaps LIVE; the setup banner text runs under its button (screenshot). Ribbon TRANSP is not mirrored on program load (`program_mirror.rs` has no transpose; code read only).

## F. Preset browser, Save modal, plugin editor

### Browser and Save modal

| Control | Expected | Result | How |
|---|---|---|---|
| Scope tabs All/Organ/Piano/Synth | filter lists | works | B |
| Search field | filters by name | works | B |
| Bank A/B filters, All Banks, User Library | filter programs | works for archive programs; user presets saved to a bank never listed there | B |
| Category filter | filter | works (name heuristic) | B |
| Favorites filter + row star | show favorites | works for row star; broken for top-bar star (D2) | B, C |
| Row click (audition) / double click / Keep open | load, close unless keep open | works | B |
| Load & Close, X, Esc | close | works | B |
| + New (browser) | open Save modal, close browser | broken: browser stays open behind the modal (D3); it saves the current sound, not an init program | B |
| Import | native picker, merge bank | not verified (native dialog) | - |
| Inspector layer rows | 7 layer lines | works (also unit test) | C |
| Inspector header "A:11 · Bank B" | program's bank | broken: shows the selected bank filter (D6) | B |
| Duplicate as User Preset | Save modal "X Copy" | works (but D1) | C |
| Inspector Edit/Overwrite, Delete (two click) | edit / delete | works; "Confirm?" stays armed after closing the browser (D5) | B |
| Right click user preset menu | Edit, Overwrite, Delete | works; Delete has no confirmation (D5) | B |
| Save name / category / notes | stored | works | B |
| Save BANK select | preset appears under that bank | broken: no effect on any filter (D4) | B |
| Save as New / Overwrite / Update | store the sound | broken: keeps only organ A drawbars, synth cutoff, resonance (D1) | B |
| Cancel | close | works | B |
| Persistence of favorites and presets | across restart | works (persist/shared_prefs tests) | C |

### Plugin editor

| Control | Expected | Result | How |
|---|---|---|---|
| Init chip (Organ, Piano, Synth) | init layer | broken: unmapped, nothing happens | P |
| PED (tap by pedal) | toggle pedal tap | broken: chip lights, command unmapped | P |
| CLK value / TAP | set tempo | broken: MasterBpm unmapped although `master_bpm` param exists | P (click), C |
| Morph CLEAR | clear morph | broken: ClearMorph unmapped | C |
| Synth filter type HP/BP/Ladder/LP24/LP12 | change filter | broken: chip moves, no param, not dimmed (`_ => {}`) | P, C |
| Synth octave -/+ | shift octave | broken: display changes, nothing written | P |
| Detune, mod-env Atk/Dec | change sound | broken: SynthParam::Detune/OscEnvAttack/OscEnvDecay dropped by `_ => {}` (no unmapped count) | P (Detune), C |
| Filter/drive/res/cutoff, Osc Env, drawbars, levels, FX knobs, rotary drive, transpose, scene, split | write + read back | works | P (title `*` is the only reopen diff) |
| Organ model Vox/Farf/Pipe, percussion, scanner V/C, rotary Slow/Fast/Stop, osc mode, reverb types, arp pattern steps | write + read back | works | P |
| B3 Bass chip | read back on reopen | broken (written `organx_b3_bass`, not read) | P |
| Rotary Close, drawbar Live/Preset, percussion Poly, vib B | read back | broken | P |
| Organ octave -/+ | read back | broken (shows +0) | P |
| Sus / PB / Aux strip chips (all sections) | read back | broken | P |
| Synth Hold, Arp Run, KB Sync, Mst Clk, range 1..4 Oct, LFO shape, LFO dest, LFO Sync | read back | broken | P |
| FX PP, Ana, Comp Fast, Rev Bright, Rev Chor, Glb/Grp P/Grp S | read back | broken (mode chips reset while params keep the copies) | P |
| Footer pitch range ±7/±12 | read back | broken (shows ±2) | P, C |
| Settings tab menu rows | show host/project values | broken: rows read `modern.menu_values`, which the plugin never fills | C |
| Loaded program after window reopen / project reload | name and program-owned values shown | likely broken: new EditorState never reads the saved sound, panel starts at defaults | C, not driven |
| Browser/Save in DAW (typing, native dialogs, automation in a real host) | | not verified (no DAW) | - |

### Defects

D1. User preset stores 3 values only. `modern_ui/state.rs:131-141` (`UserPresetEntry`), apply at `overlays/browser.rs` `load_user_idx` block, save at `overlays/save.rs`. Organ model, layers, effects, piano are lost. Fix: store the whole program (encode the live state as `.ns4p` bytes like `saved_sound::SavedProgram`) in `StoredPreset` with serde default; larger change, owner decision. Spec visual-style-and-panel.md:447 says "Loads user preset".
D2. Top-bar star key is `state.prog_id` ("A:11"); browser keys are the archive entry path (`modern_ui/mod.rs:500-505` vs `browser.rs` `fav_key`). Fix: one `current_fav_key()` = `browser_selected`/`last_program_entry` else prog_id, used by the star. Small, testable.
D3. `overlays/browser.rs` "+ New" sets `modern.browser_open = false` but `keep_open` stays true and overwrites it at the end of the function. Fix: `keep_open = false`. One line, test: after click browser_open false.
D4. Save BANK select writes `save_bank`, never used by `collect_browser_items` (user presets only in idx 0/1); options are only A/B/C. Fix: list user presets whose `bank` starts with "Bank X" in that filter, or remove the select.
D5. Context-menu Delete deletes at once; inspector confirm id `ndm1_browser_confirm_del` is not cleared on close. Fix: route menu Delete through the same confirm; clear on close.
D6. Inspector header uses `active_bank_label` (the filter), `browser.rs` INSPECTOR column.
D7. `open_save_modal_for_target` else branch (`state.rs:~470`) keeps the previous `save_notes` (and category/bank): notes "note-one" appeared when saving a factory program. Fix: clear notes there. One line.
P1. Plugin unmapped: `map_program.rs:51` (`MasterBpm`, `PedalTap`, `ClearMorph`, `LayerInit`), `map_synth.rs:122` `SoundInit`. Fix: MasterBpm -> `master_bpm` write (+ read back); the others either engine-side loader jobs or dim/disable the chips.
P2. `map_synth.rs` final `_ => {}`: FilterModel, Octave, Detune, OscEnvAttack/Decay (and others) silently dropped though the comment says "controls are dimmed" (modern UI dims nothing). Fix: add params or disable in plugin.
P3. `editor/readback_modern.rs` only syncs transpose, scene, split, scanner A, synth B/C views, arp pattern. Add sync for the fields listed above (b3_bass, close mic, live, poly perc, octave, sus/pb/aux, kb hold, LFO/arp chips, fx chips, sharing modes, pstick range, menu_values).
P4. Editor does not mirror the saved program on open (`draw.rs` `EditorState::with_library`). Fix: apply `library_state.sound()` program to panel on creation; confirm with a test first.

### Overlap with open PR #1427
Touches `editor/{draw,mod,prefs}.rs`, `modern_ui/{footer,mod,persist,state,stage_sync}.rs`: P4, D2, D7 would collide. `overlays/browser.rs`, `save.rs`, `readback_modern.rs`, `map_*.rs` are not in it.
PR #1492 touches `plugin/src/firmware_params.rs`, #1467 `fx_variation_params.rs`.

## Implications

- The panel holds its own copy of most values and only a few are refreshed from the engine or the program. Defects 1 and 2 and most "stale" rows share that cause.
- The plugin editor has a second, separate mapping (`editor/map_*.rs`, `readback*.rs`) that drops unknown commands silently.

## Follow-ups

- Owner review of decision D1509 (proposed, from #1509) and of the knob follow-the-program change (#1516).
- Owner decisions: what a user preset stores (F, D1); whether panel knobs follow a loaded program or behave like physical pots (C, D1).
- Missing controls (Synth oscillator, filter envelope, arp; FX delay time, amp model; computer keyboard group; split editor; firmware options bar) are feature work, not fixes.
- Run the not-tested items above on real hardware and in DAW hosts.
