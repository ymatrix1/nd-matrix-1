# Modern UI control coverage

Checked date: 2026-12-27.

Sources: `crates/nord-panel` (inventory, menus, dial table), a read of `crates/nord-gui/src/modern_ui` and `crates/nord-plugin/src`, and the Nord Stage 4 User Manual v1.6X Edition N (not committed).

Question: does every control of the hardware exist in the Modern UI, reach the engine and have a host parameter?

## How to read it

- **In UI**: `full`, `partial` or `missing`. A `full` row has a line in `crates/nord-gui/data/modern_controls.tsv` that a test checks against the source. The test proves that the text is there, not that the control behaves like the hardware.
- **Wired**: what the audit read in the code. It was not run for this table.
- **Binding**: the inventory binding (host parameter id, `engine:`, `ui:`, `UiOnly`).
- **Law source**: the inventory provenance and manual page. `Verified` there means the manual names the control. It does **not** mean the range or law was checked against the firmware or the LLE. That check belongs to the change that adds or completes each control.

## Totals

| Section | full | partial | missing |
|---|---|---|---|
| Master | 7 | 1 | 3 |
| Organ | 23 | 25 | 2 |
| Piano | 24 | 5 | 3 |
| Program | 22 | 11 | 23 |
| Synth | 29 | 26 | 18 |
| Effects | 30 | 5 | 15 |
| Keybed | 0 | 2 | 0 |
| Menu | 103 | 30 | 0 |
| Synth dial | 8 | 6 | 31 |
| Inventory gap | 0 | 0 | 14 |
| **All** | 246 | 111 | 109 |

## Master

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `master.level` | MASTER LEVEL | full | yes | Bound("master_level") | Assumed, p11 |
| `master.mod_wheel` | MODULATION WHEEL | full | yes | Bound("mod_wheel") | Assumed, p38 |
| `master.pitch_stick` | PITCH STICK | full | yes | UiOnly("MIDI pitch bend through the keyboard path (Local Control gate), no host parameter; range: Synth PSTICK/RNG list, Organ and Piano fixed at 2 semitones") | Verified, p18 |
| `rotary.drive` | ROTARY DRIVE | full | yes | Bound("rotary_drive") | Verified, p53 |
| `rotary.speed` | SLOW/STOP - FAST | full | yes | Bound("rotary_speed_fast") | Verified, p53 |
| `rotary.stop_mode` | STOP MODE | partial | partly: Only a Stop chip (slow + stop mode). Clicking Slow or Fast sends stop_mode=false, so STOP MODE cannot stay on while toggling speed. | Bound("organx_stop_mode") | Verified, p53 |
| `rotary.stop_angle` | ANGLE (rotor stop position) | missing | no: No Modern UI element. Engine supports it: OrganEdit::RotaryStopAngle, rotary_stop_angle, host organy_stop_angle_{n}. | Bound("organy_stop_angle_{n}") | Verified, p53 |
| `rotary.angle` | ANGLE (mic separation) | missing | no: No Modern UI element. Engine supports it: OrganEdit::RotaryAngle, rotary_mic_angle_deg, host organy_mic_angle_{n}. | Bound("organy_mic_angle_{n}") | Assumed, p53 |
| `rotary.organ` | ORGAN (route to rotary) | missing | no: No rotary routing button. Engine supports it: OrganEdit::RotaryOrgan, host organy_rotary_on_{n}. | Bound("organy_rotary_on_{n}") | Verified, p53 |
| `rotary.close_mic` | CLOSE MIC | full | yes | Bound("organx_close_mic") | Verified, p53 |
| `rotary.speed_leds` | SLOW / FAST LEDs | full | yes | UiOnly("derived from the speed state") | Assumed, p53 |

## Organ

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `organ.on` | ON | full | yes | Bound("organ_a_enabled") | Verified, p18 |
| `organ.solo` | SOLO (hold ON) | full | yes | UiOnly("temporary monitor mode, not stored in the program (p.43)") | Verified, p18 |
| `organ.fx_focus_led` | FX FOCUS | full | yes | UiOnly("mirrors which section's effects are focused") | Verified, p18 |
| `organ.layer.a` | LAYER | full | yes | Bound("organ_a_enabled") | Verified, p18 |
| `organ.focus_led.a` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p18 |
| `organ.fader.a` | LEVEL | full | yes | Bound("organ_a_level") | Verified, p18 |
| `organ.ladder.a` | LEVEL LEDs | missing | no: No LED ladder; fader fill shows the set value only, not the morphed level. Engine publishes Telemetry::layer_level, unused by Modern UI. | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p18 |
| `organ.aux_led.a` | AUX KB | partial | partly: Single Aux chip (interactive) shows only the focused layer; no per-layer A/B LEDs. Telemetry::aux_mask unused. | Bound("auxkb_organ") | Verified, p45 |
| `organ.layer.b` | LAYER | full | yes | Bound("organ_b_enabled") | Verified, p18 |
| `organ.focus_led.b` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p18 |
| `organ.fader.b` | LEVEL | full | yes | Bound("organ_b_level") | Verified, p18 |
| `organ.ladder.b` | LEVEL LEDs | missing | no: No LED ladder; fader fill shows the set value only, not the morphed level. Engine publishes Telemetry::layer_level, unused by Modern UI. | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p18 |
| `organ.aux_led.b` | AUX KB | partial | partly: Single Aux chip (interactive) shows only the focused layer; no per-layer A/B LEDs. Telemetry::aux_mask unused. | Bound("auxkb_organ") | Verified, p45 |
| `organ.octave_down` | OCTAVE SHIFT - | full | yes | Bound("organx_octave_{n}") | Verified, p18 |
| `organ.octave_up` | OCTAVE SHIFT + | full | yes | Bound("organx_octave_{n}") | Verified, p18 |
| `organ.kb_zone_down` | KB ZONE - | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p18 |
| `organ.kb_zone_up` | KB ZONE + | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p18 |
| `organ.zone_leds` | KB ZONE LEDs (4 green) | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p18 |
| `organ.sustped` | SUSTPED | full | yes | Bound("ped_sustped_{n}") | Verified, p18 |
| `organ.pstick` | PSTICK | full | yes | Bound("ped_pstick_{n}") | Verified, p18 |
| `organ.model` | ORGAN MODEL | full | yes | Bound("organ_model") | Verified, p18 |
| `organ.model_leds` | MODEL LEDs (6) | full | yes | UiOnly("six models: B3, B3 Bass, Vox, Farf, Pipe 1, Pipe 2") | Verified, p18 |
| `organ.preset` | PRESET | full | yes | Bound("organz_drawbar_live_{n}") | Verified, p21 |
| `organ.sync` | SYNC | partial | partly: Sync chip works in standalone; plugin map_organ writes nothing for SyncPreset (organz_sync_{n} not writable), so only the UI copy changes. | Bound("organz_sync_{n}") | Verified, p21 |
| `organ.drawbar.1` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_1_16") | Verified, p19 |
| `organ.drawbar_ladder.1` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.2` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_2_5_1_3") | Verified, p19 |
| `organ.drawbar_ladder.2` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.3` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_3_8") | Verified, p19 |
| `organ.drawbar_ladder.3` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.4` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_4_4") | Verified, p19 |
| `organ.drawbar_ladder.4` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.5` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_5_2_2_3") | Verified, p19 |
| `organ.drawbar_ladder.5` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.6` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_6_2") | Verified, p19 |
| `organ.drawbar_ladder.6` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.7` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_7_1_3_5") | Verified, p19 |
| `organ.drawbar_ladder.7` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.8` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_8_1_1_3") | Verified, p19 |
| `organ.drawbar_ladder.8` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.drawbar.9` | DRAWBAR | partial | partly: Live positions and layer A preset work; in plugin a layer B preset edit writes no parameter (engine unchanged). Standalone OK. No morph assign. | Bound("drawbar_9_1") | Verified, p19 |
| `organ.drawbar_ladder.9` | DRAWBAR LEDs (1-8) | partial | partly: Only continuous fill bar plus number; no 8 LEDs, stays lit in Drawbar Live (hardware unlit). | UiOnly("shows the stored preset value, unlit in Drawbar Live") | Verified, p21 |
| `organ.vibrato_selector` | VIB/CHORUS V1-C3 | full | yes | Bound("organx_scanner_{n}") | Verified, p19 |
| `organ.vibrato_on.a` | VIB/CHORUS ON A | full | yes | Bound("organx_scanner_{n}") | Verified, p19 |
| `organ.vibrato_on.b` | VIB/CHORUS ON B | full | yes | Bound("organx_scanner_{n}") | Verified, p19 |
| `organ.perc_on` | PERCUSSION ON | partial | partly: Layer A works; in plugin layer B percussion edit writes no parameter (engine unchanged). Standalone OK. | Bound("organ_perc_enable") | Verified, p20 |
| `organ.perc_volume` | VOLUME SOFT | partial | partly: Layer A works; in plugin layer B percussion edit writes no parameter (engine unchanged). Standalone OK. | Bound("organ_perc_soft") | Verified, p20 |
| `organ.perc_decay` | DECAY FAST | partial | partly: Layer A works; in plugin layer B percussion edit writes no parameter (engine unchanged). Standalone OK. | Bound("organ_perc_fast") | Verified, p20 |
| `organ.perc_third` | HARMONIC THIRD | partial | partly: Layer A works; in plugin layer B percussion edit writes no parameter (engine unchanged). Standalone OK. | Bound("organ_perc_third") | Verified, p20 |
| `organ.perc_poly` | POLY (Shift+Volume) | full | yes | Bound("organz_poly_perc_{n}") | Verified, p20 |

## Piano

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `piano.on` | ON | full | yes | Bound("piano_a_enabled") | Verified, p23 |
| `piano.solo` | SOLO (hold ON) | full | yes | UiOnly("temporary monitor mode, not stored in the program (p.43)") | Verified, p23 |
| `piano.fx_focus_led` | FX FOCUS | full | yes | UiOnly("mirrors which section's effects are focused") | Verified, p23 |
| `piano.layer.a` | LAYER | full | yes | Bound("piano_a_enabled") | Verified, p23 |
| `piano.focus_led.a` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p23 |
| `piano.fader.a` | LEVEL | full | yes | Bound("piano_a_level") | Verified, p23 |
| `piano.ladder.a` | LEVEL LEDs | missing | no: No LED ladder; fader fill shows the set value only, not the morphed level. Engine publishes Telemetry::layer_level, unused by Modern UI. | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p23 |
| `piano.aux_led.a` | AUX KB | partial | partly: Single Aux chip (interactive) shows only the focused layer; no per-layer A/B LEDs. Telemetry::aux_mask unused. Hidden while no piano library is loaded. | Bound("auxkb_piano") | Verified, p45 |
| `piano.layer.b` | LAYER | full | yes | Bound("piano_b_enabled") | Verified, p23 |
| `piano.focus_led.b` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p23 |
| `piano.fader.b` | LEVEL | full | yes | Bound("piano_b_level") | Verified, p23 |
| `piano.ladder.b` | LEVEL LEDs | missing | no: No LED ladder; fader fill shows the set value only, not the morphed level. Engine publishes Telemetry::layer_level, unused by Modern UI. | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p23 |
| `piano.aux_led.b` | AUX KB | partial | partly: Single Aux chip (interactive) shows only the focused layer; no per-layer A/B LEDs. Telemetry::aux_mask unused. Hidden while no piano library is loaded. | Bound("auxkb_piano") | Verified, p45 |
| `piano.octave_down` | OCTAVE SHIFT - | full | yes | Bound("pianox_octave_{n}") | Verified, p23 |
| `piano.octave_up` | OCTAVE SHIFT + | full | yes | Bound("pianox_octave_{n}") | Verified, p23 |
| `piano.kb_zone_down` | KB ZONE - | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p23 |
| `piano.kb_zone_up` | KB ZONE + | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p23 |
| `piano.zone_leds` | KB ZONE LEDs (4 green) | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p23 |
| `piano.sustped` | SUSTPED | full | yes | Bound("ped_sustped_{n}") | Verified, p23 |
| `piano.pstick` | PSTICK | partial | partly: PB chip sends for both layers, but in standalone a program load does not update modern.piano_pb (mirror writes piano_ui.pstick), so the lit state can be stale. Plugin readback is correct. | Bound("ped_pstick_{n}") | Verified, p23 |
| `piano.type` | TYPE | partial | partly: Chips set only the engine category field (affects timbre); no piano model of that type is selected or loaded, so the sample does not change. | Bound("piano_category") | Verified, p24 |
| `piano.type_leds` | TYPE LEDs (6) | partial | partly: Shows stored category; loading a model into layer B from the browser does not update layer B view (poll compares against piano_ui.focus, which Modern UI never sets). | UiOnly("Grand, Upright, Electric, Clav, Digital, Misc") | Verified, p24 |
| `piano.select_dial` | PIANO SELECT | full | yes | UiOnly("walks the models of the TYPE in the loaded piano library; the library is GUI state, no host parameter") | Verified, p24 |
| `piano.list` | LIST (Shift+dial) | full | yes | UiOnly("list view of models") | Verified, p25 |
| `piano.info` | INFO | missing | no: No model version/size screen (browser shows only title, filename on hover). Display only; no engine command needed. | UiOnly("model version and size screen") | Verified, p25 |
| `piano.soft_release` | SOFT RELEASE | full | yes | Bound("pianox_soft_release_{n}") | Verified, p25 |
| `piano.string_res` | STRING RES | full | yes | Bound("piano_string_res") | Verified, p25 |
| `piano.ped_noise` | PED NOISE | full | yes | Bound("piano_pedal_noise") | Verified, p25 |
| `piano.kb_touch` | KB TOUCH | full | yes | Bound("piano_touch") | Verified, p25 |
| `piano.dyn_comp` | DYN COMP 1/2/3 | full | yes | Bound("pianox_dyn_comp_{n}") | Verified, p25 |
| `piano.timbre` | TIMBRE | full | yes | Bound("piano_timbre") | Verified, p26 |
| `piano.unison` | UNISON 1/2/3 | full | yes | Bound("pianox_unison_{n}") | Verified, p26 |

## Program

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `program.oled` | PROGRAM DISPLAY | full | yes | UiOnly("drawn by the OLED renderer (B8d)") | Verified, p38 |
| `program.dial` | PROGRAM DIAL | full | yes | Bound("ui:program.dial") | Verified, p41 |
| `program.list` | LIST (Shift+dial) | full | yes | UiOnly("list view of programs") | Verified, p41 |
| `program.shift.left` | SHIFT / EXIT | missing | no: Modifier key; no Shift layer in Modern UI (UI-only, no engine command) | UiOnly("modifier key") | Verified, p44 |
| `program.shift.right` | SHIFT (Layer Effects side) | missing | no: Modifier key; no Shift layer in Modern UI (UI-only, no engine command) | UiOnly("second modifier key") | Verified, p44 |
| `program.page_down` | PAGE - | missing | no: No page control; browser list only scrolls (UI-only) | UiOnly("moves the program-list browse cursor; the program changes only when a Program button picks a slot") | Verified, p41 |
| `program.page_up` | PAGE + | missing | no: No page control; browser list only scrolls (UI-only) | UiOnly("moves the program-list browse cursor; the program changes only when a Program button picks a slot") | Verified, p41 |
| `program.bank_down` | BANK - (Shift+Page) | partial | partly: Bank filter rows only, no step buttons | UiOnly("moves the program-list browse cursor; the program changes only when a Program button picks a slot") | Verified, p41 |
| `program.bank_up` | BANK + (Shift+Page) | partial | partly: Bank filter rows only, no step buttons | UiOnly("moves the program-list browse cursor; the program changes only when a Program button picks a slot") | Verified, p41 |
| `program.button.1` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.2` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.3` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.4` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.5` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.6` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.7` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.button.8` | PROGRAM 1-8 | missing | no: No 1-8 slot buttons; programs load via browser/arrows (LibraryState::load_program_entry exists) | Bound("ui:program.slot") | Verified, p44 |
| `program.menu.system` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.sound` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.organize` | MENU (Shift+Program n) | partial | partly: Organize actions are disabled | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.aux_kb` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.output` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.pedal` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.midi` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.menu.extern` | MENU (Shift+Program n) | full | yes | UiOnly("opens the menu screen; its items are bound in nord_panel::menus") | Assumed, p44 |
| `program.prog_view` | PROG VIEW | missing | no: No OLED home-view cycling (UI-only) | UiOnly("cycles the OLED home view (name, category, ...); changes no sound parameter") | Verified, p42 |
| `program.preset_name` | PRESET NAME (Shift+Prog View) | missing | no: No latch; name is always shown in the top-bar pill (UI-only) | UiOnly("shows the program name on the OLED while latched; changes no sound parameter") | Verified, p42 |
| `program.live_mode` | LIVE MODE | partial | partly: Disabled LIVE chip, sends nothing (OQ66); engine has ProgramEdit::Snapshot/Recall for slots | Bound("ui:program.live_mode") | Verified, p44 |
| `program.num_pad` | NUM PAD (Shift+Live Mode) | missing | no: No numeric entry (UI-only) | Bound("ui:program.num_pad") | Verified, p44 |
| `program.store` | STORE | partial | partly: Saves a UI user preset with only organ drawbars, synth cutoff and resonance; no ProgramEdit::Snapshot of full state | Bound("ui:program.store") | Verified, p41 |
| `program.store_as` | STORE AS (Shift+Store) | partial | partly: Name/bank/category/notes entry works; stored sound is only drawbars, cutoff, resonance | Bound("ui:program.store_as") | Verified, p42 |
| `program.solo` | SOLO | full | yes | UiOnly("monitor mode, not stored") | Verified, p42 |
| `program.undo` | UNDO (Shift+Solo) | partial | partly: Standalone only: the plugin has no engine Undo | Bound("ui:program.undo") | Verified, p42 |
| `program.section_edit` | SECTION EDIT | missing | no: Not drawn and FxUi.section_edit never set; FX engine path exists (FxUi::after_edit/section_edits), plugin handles section_edit in edits | Bound("ui:program.section_edit") | Verified, p43 |
| `program.layer_init` | LAYER INIT (Shift+Section Edit) | full | yes | Bound("ui:program.layer_init") | Verified, p43 |
| `program.mon_copy` | MON/COPY | missing | no: Engine supports ProgramEdit::Copy(CopyItem::Layer/Fx/Morph/Program) and Swap | Bound("ui:program.mon_copy") | Verified, p43 |
| `program.paste` | PASTE (Shift+Mon/Copy) | missing | no: Engine supports ProgramEdit::Paste(CopyItem) | Bound("ui:program.paste") | Verified, p43 |
| `program.layer_scene_ii` | LAYER SCENE II | full | yes | Bound("layer_scene_ii") | Verified, p43 |
| `program.midi_led` | MIDI | missing | no: Not drawn; telemetry::ActivityLed / midi_in_count already exist in nord-gui telemetry.rs | UiOnly("blinks on incoming MIDI") | Verified, p41 |
| `program.extern_led` | EXTERN | missing | no: Not drawn; telemetry.rs has the EXTERN ActivityLed | UiOnly("blinks on outgoing Extern MIDI") | Verified, p41 |
| `morph.wheel` | MORPH ASSIGN WHEEL | partial | partly: Pill shows level and highlights knobs, but turning a knob sends no ProgramEdit::MorphDepth (engine and plugin morph_assign params support it) | Bound("ui:program.morph_assign") | Verified, p38 |
| `morph.at` | MORPH ASSIGN A.T. | partial | partly: Pill shows level and highlights knobs, but turning a knob sends no ProgramEdit::MorphDepth (engine and plugin morph_assign params support it) | Bound("ui:program.morph_assign") | Verified, p38 |
| `morph.ctrlped` | MORPH ASSIGN CTRLPED | partial | partly: Pill shows level and highlights knobs, but turning a knob sends no ProgramEdit::MorphDepth (engine and plugin morph_assign params support it) | Bound("ui:program.morph_assign") | Verified, p38 |
| `morph.clear` | CLEAR MORPH (Shift+Assign) | full | yes | Bound("ui:program.morph_clear") | Verified, p39 |
| `split.on_set` | SPLIT ON/SET | partial | partly: On/off only; no SET (point editing) | Bound("split_enabled") | Verified, p39 |
| `split.set_key` | SET KEY (Shift+Split) | missing | no: No split-point editor although the chip tooltip mentions a Split screen; engine ProgramEdit::Split(SplitCfg), host split_1..3_note/crossfade | Bound("ui:program.split_set_key") | Verified, p39 |
| `split.leds` | SPLIT L / M / H LEDs | full | yes | UiOnly("show which split points are active") | Verified, p15 |
| `mst_clk.tap_set` | MST CLK TAP/SET | full | yes | Bound("master_bpm") | Verified, p40 |
| `mst_clk.pedal_tap` | PEDAL TAP (Shift+Mst Clk) | full | yes | Bound("ui:program.pedal_tap") | Verified, p40 |
| `transp.on_set` | TRANSP ON/SET | full | yes | Bound("prog_transpose") | Verified, p40 |
| `transp.panic` | PANIC (Shift+Transp) | full | yes | Bound("ui:program.panic") | Verified, p40 |
| `preset_library.organ` | PRESET LIBRARY ORGAN | full | yes | Bound("ui:program.preset_library") | Verified, p41 |
| `preset_library.piano` | PRESET LIBRARY PIANO | full | yes | Bound("ui:program.preset_library") | Verified, p41 |
| `preset_library.synth` | PRESET LIBRARY SYNTH | full | yes | Bound("ui:program.preset_library") | Verified, p41 |
| `preset_library.single_piano` | SINGLE LAYER (Shift+Piano) | missing | no: Browser always calls load_preset_entry(.., None, ..); engine ProgramEdit::LoadPreset{single} supports it | Bound("ui:program.preset_library") | Verified, p42 |
| `preset_library.single_synth` | SINGLE LAYER (Shift+Synth) | missing | no: Browser always calls load_preset_entry(.., None, ..); engine ProgramEdit::LoadPreset{single} supports it | Bound("ui:program.preset_library") | Verified, p42 |

## Synth

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `synth.on` | ON | full | yes | Bound("synth_a_enabled") | Verified, p27 |
| `synth.solo` | SOLO (hold ON) | full | yes | UiOnly("temporary monitor mode, not stored in the program (p.43)") | Verified, p27 |
| `synth.fx_focus_led` | FX FOCUS | full | yes | UiOnly("mirrors which section's effects are focused") | Verified, p27 |
| `synth.layer.a` | LAYER | full | yes | Bound("synth_a_enabled") | Verified, p27 |
| `synth.focus_led.a` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p27 |
| `synth.fader.a` | LEVEL | full | yes | Bound("synth_a_level") | Verified, p27 |
| `synth.ladder.a` | LEVEL LEDs | partial | partly: fader fill shows the set level only; morphed level (telemetry) not shown | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p27 |
| `synth.aux_led.a` | AUX KB | partial | partly: one Aux chip shows/sets the focused layer only; no per-layer LEDs at once | Bound("auxkb_synth") | Verified, p45 |
| `synth.layer.b` | LAYER | full | yes | Bound("synth_b_enabled") | Verified, p27 |
| `synth.focus_led.b` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p27 |
| `synth.fader.b` | LEVEL | full | yes | Bound("synth_b_level") | Verified, p27 |
| `synth.ladder.b` | LEVEL LEDs | partial | partly: fader fill shows the set level only; morphed level (telemetry) not shown | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p27 |
| `synth.aux_led.b` | AUX KB | partial | partly: one Aux chip shows/sets the focused layer only; no per-layer LEDs at once | Bound("auxkb_synth") | Verified, p45 |
| `synth.layer.c` | LAYER | full | yes | Bound("synth_c_enabled") | Verified, p27 |
| `synth.focus_led.c` | LAYER FOCUS | full | yes | UiOnly("blinking LED shows the focused layer") | Verified, p27 |
| `synth.fader.c` | LEVEL | full | yes | Bound("synth_c_level") | Verified, p27 |
| `synth.ladder.c` | LEVEL LEDs | partial | partly: fader fill shows the set level only; morphed level (telemetry) not shown | UiOnly("shows the morphed level (telemetry, B10)") | Assumed, p27 |
| `synth.aux_led.c` | AUX KB | partial | partly: one Aux chip shows/sets the focused layer only; no per-layer LEDs at once | Bound("auxkb_synth") | Verified, p45 |
| `synth.octave_down` | OCTAVE SHIFT - | full | yes | Bound("ui:synth.octave") | Verified, p27 |
| `synth.octave_up` | OCTAVE SHIFT + | full | yes | Bound("ui:synth.octave") | Verified, p27 |
| `synth.kb_zone_down` | KB ZONE - | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p27 |
| `synth.kb_zone_up` | KB ZONE + | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p27 |
| `synth.zone_leds` | KB ZONE LEDs (4 green) | full | yes | Bound("engine:split_router.layer_zone_masks") | Verified, p27 |
| `synth.sustped` | SUSTPED | full | yes | Bound("ped_sustped_{n}") | Verified, p28 |
| `synth.pstick` | PSTICK/RNG | partial | partly: "PB" chip writes all three layers (engine has SynthEdit::PstickLayer / ped_pstick_{n} per layer); range chips in footer.rs offer only 2/7/12 of engine 1..12 and inverted | Bound("ped_pstick_{n}") | Verified, p28 |
| `synth.oled` | SYNTH DISPLAY | partial | partly: no OLED; only sound name header and a scope drawing; no parameter pages | UiOnly("drawn by the OLED renderer (B8d)") | Verified, p27 |
| `synth.dial.left` | LEFT DIAL | partial | partly: no dial; only some of its parameters have on-screen equivalents (osc mode/filter type/LFO wave/envelope attack chips and knobs); see dial: lines | Bound("dial:left") | Verified, p28 |
| `synth.dial.middle` | MIDDLE DIAL | partial | partly: no dial; only some of its parameters have on-screen equivalents (decay knobs, preset -/+); see dial: lines | Bound("dial:middle") | Verified, p28 |
| `synth.dial.right` | RIGHT DIAL | partial | partly: no dial; only some of its parameters have on-screen equivalents (amp release, Drive, pattern steps); see dial: lines | Bound("dial:right") | Verified, p28 |
| `synth.dial_info` | INFO (Shift+left dial) | missing | no: no sample info screen in Modern UI (display only, no engine command) | UiOnly("sample info screen") | Verified, p29 |
| `synth.dial_list` | LIST (Shift+dial) | partial | partly: sound field opens a list of samples/presets; no waveform list | UiOnly("list view of waveforms or samples") | Verified, p29 |
| `synth.mode` | MODE (Samples/Analog) | full | yes | Bound("synth_osc_mode") | Verified, p28 |
| `synth.extern` | EXTERN (Shift+Mode) | missing | no: engine supports SynthEdit::Extern{layer,on} -> set_layer_extern, host midix_xon_{n}; Settings Extern tab only configures the menu | Bound("engine:set_layer_extern") | Verified, p46 |
| `synth.waveform` | WAVEFORM | missing | no: no waveform selector (name shown only); engine SynthParam::Waveform/PureWave/WavetableIndex/FmRatio/FmWave | Bound("ui:synth.page.waveform") | Verified, p29 |
| `synth.sound_init` | SOUND INIT (Shift+Waveform) | partial | partly: Init chip is Layer Init (drops sample/waveform), not Sound Init; engine SynthEdit::SoundInit is never sent | Bound("engine:synth_a.sound_init") | Verified, p37 |
| `synth.osc.ctrl` | OSC CTRL | partial | partly: "Detune" knob writes supersaw_detune only; SynthParam::OscCtrl (pulse width, FM amount) never sent; morph pills only highlight; dragging does not assign a morph | Bound("ui:synth.osc_ctrl") | Verified, p28 |
| `synth.osc.pitch_smp` | PITCH/SMP | partial | partly: sample selection via browser only; no pitch/fine (SynthParam::PitchCents) or sample options | Bound("ui:synth.page.pitch_smp") | Verified, p28 |
| `synth.osc.env_to_pitch` | ENV TO PITCH (Shift+Pitch/Smp) | full | yes | Bound("synthx_osc_env_pitch_{n}") | Verified, p33 |
| `synth.osc.envelope` | OSC ENVELOPE | partial | partly: Mod A / Mod D knobs, capped at 1 s; no Release (SynthParam::OscEnvRelease) | Bound("ui:synth.page.env_osc") | Verified, p33 |
| `synth.osc.env_amt` | OSC ENV AMT | full | yes | Bound("synthx_osc_env_{n}") | Verified, p33 |
| `synth.osc.velocity` | OSC VELOCITY (Shift+Envelope) | missing | no: engine SynthParam::OscEnvVelocity | Bound("ui:synth.osc_velocity") | Verified, p33 |
| `synth.filter.type` | FILTER TYPE | partial | partly: five FilterModel chips; no KBD TRK (SynthParam::KbTrack, synthx_kb_track_{n}) page; no filter Off (FilterOn) | Bound("ui:synth.page.filter_type") | Verified, p31 |
| `synth.filter.freq` | FILTER FREQ | full | yes | Bound("synth_filter_cutoff") | Verified, p32 |
| `synth.filter.res` | FILTER RES | full | yes | Bound("synth_filter_resonance") | Verified, p32 |
| `synth.filter.env_amt` | FILTER ENV AMT | missing | no: engine SynthParam::FilterEnvAmount, host synthx_filter_env_{n}; the "Osc Env" knob is the osc amount | Bound("synthx_filter_env_{n}") | Verified, p32 |
| `synth.filter.envelope` | FILTER ENVELOPE | missing | no: engine SynthParam::FilterEnvAttack/Decay/Release | Bound("ui:synth.page.env_filter") | Verified, p33 |
| `synth.filter.velocity` | FILTER VELOCITY (Shift+Envelope) | missing | no: engine SynthParam::FilterEnvVelocity | Bound("ui:synth.filter_velocity") | Verified, p33 |
| `synth.filter.group` | FILTER GROUP (Shift+Type) | missing | no: engine SynthEdit::Group{Filter} | Bound("ui:synth.group_filter") | Verified, p32 |
| `synth.lfo.waveform` | LFO WAVEFORM | partial | partly: 4 of 5 shapes; SawDown not offered | Bound("synthm_lfo_shape_{n}") | Verified, p34 |
| `synth.lfo.dest` | LFO DESTINATION | partial | partly: Flt/Osc/Ctrl; cannot set Off (LfoDestination::Off) | Bound("synthm_lfo_dest_{n}") | Verified, p34 |
| `synth.lfo.rate` | LFO RATE/TIME | full | yes | Bound("synthm_lfo_rate_{n}") | Verified, p34 |
| `synth.lfo.rate_mst_clk` | LFO MST CLK (Shift+turn) | partial | partly: "Sync" toggle only; no division choice (SynthParam::LfoDivision, synthg_lfo_div) | Bound("synthg_lfo_sync_{n}") | Verified, p34 |
| `synth.lfo.mod_amt` | LFO MOD AMT | full | yes | Bound("synthm_lfo_amount_{n}") | Verified, p34 |
| `synth.lfo.group` | LFO GROUP (Shift+Waveform) | missing | no: engine SynthEdit::Group{Lfo} | Bound("ui:synth.group_lfo") | Verified, p35 |
| `synth.voice.mode` | VOICE MONO/LEGATO | missing | no: engine SynthParam::Voice, host synthx_voice_{n} | Bound("synthx_voice_{n}") | Verified, p34 |
| `synth.voice.priority` | LO / HI PRIORITY | full | yes | Bound("synthx_priority_{n}") | Assumed, p34 |
| `synth.voice.glide` | GLIDE | missing | no: engine SynthParam::Glide, host synthx_glide_{n} | Bound("synthx_glide_{n}") | Verified, p35 |
| `synth.unison` | UNISON 1/2/3 | missing | no: Synth unison: engine SynthParam::Unison, host synthx_unison_{n} (only Piano has unison chips) | Bound("synthx_unison_{n}") | Verified, p35 |
| `synth.vibrato.selector` | VIBRATO ON/DLY/WHL/A.T./PED | partial | partly: Off/Wheel/AT/Delay; ON and PED not offered (VibratoMode::On/Pedal) | Bound("synthm_vib_mode_{n}") | Verified, p37 |
| `synth.vibrato.menu` | VIBRATO MENU | missing | no: engine SynthParam::VibratoRate/Depth/Delay, host synthm_vib_rate/depth/delay_{n} | Bound("ui:synth.page.vibrato") | Assumed, p37 |
| `synth.arp.run` | ARP RUN | full | yes | Bound("ui:synth.arp_run") | Verified, p35 |
| `synth.arp.mode` | ARP / POLY / GATE | missing | no: no ARP/POLY/GATE or direction choice (Run restores stored mode); engine SynthParam::ArpMode, host synthm_arp_mode_{n} | Bound("synthm_arp_mode_{n}") | Verified, p35 |
| `synth.arp.pattern` | PATTERN (Shift+mode) | partial | partly: editing preset/steps turns pattern on; no way to turn it off (SynthParam::PatternOn, synthg_pat_on_{n}) | Bound("synthg_pat_on_{n}") | Verified, p35 |
| `synth.arp.kb_sync` | KB SYNC (Shift+Arp Run) | full | yes | Bound("synthg_kb_sync_{n}") | Verified, p37 |
| `synth.arp.rate` | ARP RATE/TIME | missing | no: no Rate knob; engine SynthParam::ArpRate, host synthm_arp_rate_{n} | Bound("synthm_arp_rate_{n}") | Verified, p36 |
| `synth.arp.rate_mst_clk` | ARP MST CLK (Shift+turn) | partial | partly: "Mst Clk" toggle only; no division choice (SynthParam::ArpDivision) | Bound("synthg_arp_sync_{n}") | Verified, p36 |
| `synth.arp.range` | ARP RANGE / GATE ENV | partial | partly: whole octaves 1-4 only; no range fractions (PatternParam range_frac) nor Gate envelope (SynthParam::GateEnv); morph pills only highlight; dragging does not assign a morph | Bound("synthm_arp_range_{n}") | Verified, p36 |
| `synth.arp.menu` | ARP MENU | partial | partly: only preset and step gate/tie; no direction, zigzag, length, accent, pan | Bound("ui:synth.page.arp") | Verified, p36 |
| `synth.arp.group` | ARP GROUP (Shift+Menu) | missing | no: engine SynthEdit::Group{Arp} | Bound("ui:synth.group_arp") | Verified, p36 |
| `synth.kb_hold` | KB HOLD | full | yes | Bound("synthg_kb_hold") | Verified, p36 |
| `synth.kb_hold_exclude` | EXCLUDE (Shift+KB Hold) | missing | no: engine SynthParam::KbHoldExclude, host synthg_hold_excl_{n} | Bound("synthg_hold_excl_{n}") | Verified, p36 |
| `synth.amp.envelope` | AMP ENVELOPE | partial | partly: Amp A/D/R knobs capped at 1 s (engine accepts up to 60 s) | Bound("ui:synth.page.env_amp") | Verified, p33 |
| `synth.amp.velocity` | AMP VELOCITY (Shift+Envelope) | missing | no: engine SynthParam::AmpVelocity | Bound("ui:synth.amp_velocity") | Verified, p33 |

## Effects

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `fx.layer_effects_on` | LAYER EFFECTS ON | full | yes | Bound("ui:fx.layer_effects_on") | Verified, p48 |
| `fx.focus.organ` | FX FOCUS ORGAN | full | yes | UiOnly("selects which Layer's effects chain the Layer Effects knobs address; no sound parameter of its own") | Verified, p48 |
| `fx.focus.piano` | FX FOCUS PIANO | full | yes | UiOnly("selects which Layer's effects chain the Layer Effects knobs address; no sound parameter of its own") | Verified, p48 |
| `fx.focus.synth` | FX FOCUS SYNTH | partial | partly: Always Synth A chain (slot 3); Synth B/C chains cannot be focused | UiOnly("selects which Layer's effects chain the Layer Effects knobs address; no sound parameter of its own") | Verified, p48 |
| `fx.focus.group_piano` | GROUP PIANO (Shift+Piano) | full | yes | Bound("fxy_group_{n}") | Verified, p48 |
| `fx.focus.group_synth` | GROUP SYNTH (Shift+Synth) | full | yes | Bound("fxy_group_{n}") | Verified, p48 |
| `mod1.on` | MOD 1 ON | full | yes | Bound("ui:fx.mod1_on") | Verified, p49 |
| `mod1.selector` | MOD 1 TYPE (6) | full | yes | Bound("mod1_type") | Verified, p49 |
| `mod1.variation` | VARIATION / PED (Shift+Selector) | missing | no: FxFlag::Mod1Variation / Mod1Ped; host fxy_mod1_var_* | Bound("fxy_mod1_var_{n}") | Verified, p49 |
| `mod1.rate` | MOD 1 RATE | full | yes | Bound("mod1_rate") | Verified, p49 |
| `mod1.mst_clk` | MOD 1 MST CLK (Shift+turn Rate) | missing | no: FxEdit::Mod1Sync; host fxz_mod1_beats_* | Bound("fxz_mod1_beats_{n}") | Verified, p50 |
| `mod1.amount` | MOD 1 AMOUNT | full | yes | Bound("fxx_mod1_amount_{n}") | Verified, p49 |
| `mod2.on` | MOD 2 ON | full | yes | Bound("ui:fx.mod2_on") | Verified, p50 |
| `mod2.selector` | MOD 2 TYPE (6) | full | yes | Bound("mod2_type") | Verified, p50 |
| `mod2.variation` | VARIATION (Shift+Selector) | missing | no: FxFlag::Mod2Variation; host fxy_mod2_var_* | Bound("fxy_mod2_var_{n}") | Verified, p50 |
| `mod2.rate` | MOD 2 RATE | full | yes | Bound("mod2_rate") | Verified, p50 |
| `mod2.amount` | MOD 2 AMOUNT | full | yes | Bound("fxx_mod2_amount_{n}") | Verified, p50 |
| `delay.on` | DELAY ON | full | yes | Bound("delay_on") | Verified, p50 |
| `delay.global` | GLOBAL (Shift+On) | partial | partly: Only via Glb tab: Delay+Comp+Reverb together, source Organ, off on leaving tab | Bound("fxy_glob_delay_{n}") | Verified, p48 |
| `delay.tempo` | DELAY TEMPO | missing | no: No time knob; FxFloat::DelayTime, host delay_ms | Bound("delay_ms") | Verified, p50 |
| `delay.mst_clk` | MST CLK (Shift+Tempo) | missing | no: FxEdit::DelaySync; host delay_sync | Bound("delay_sync") | Verified, p51 |
| `delay.feedback` | DELAY FEEDBACK | full | yes | Bound("delay_fb") | Verified, p50 |
| `delay.dry_wet` | DELAY DRY/WET | full | yes | Bound("delay_mix") | Verified, p50 |
| `delay.effects` | DELAY EFFECTS (6) | missing | no: FxEdit::DelayFx; host delay_fx | Bound("delay_fx") | Verified, p50 |
| `delay.effects_variation` | DELAY EFFECT VARIATION | missing | no: FxFlag::DelayFxVariation; host fxx_delay_fx_variation_* | Bound("fxx_delay_fx_variation_{n}") | Verified, p51 |
| `delay.filter` | DELAY FILTER LP/HP/BP | missing | no: FxEdit::DelayFilter; host delay_flt | Bound("delay_flt") | Verified, p51 |
| `delay.ping_pong` | PING PONG (Shift+Filter) | full | yes | Bound("delay_pp") | Verified, p50 |
| `delay.tap_set` | TAP/SET | missing | no: Top-bar TAP sets only Master Clock; FxFloat::DelayTime, host delay_ms | Bound("delay_ms") | Verified, p50 |
| `delay.analog` | ANALOG (Shift+Tap/Set) | full | yes | Bound("fxx_delay_analog_{n}") | Verified, p51 |
| `amp.on` | AMP SIM/EQ ON | partial | partly: No button: turning Low/Mid/High/Drv switches on, cannot switch off; LED shows state | Bound("ui:fx.amp_on") | Verified, p51 |
| `amp.drive` | DRIVE | full | yes | Bound("drive") | Verified, p51 |
| `amp.model` | AMP MODEL (Twin/JC/Small) | missing | no: FxEdit::Cabinet; host cabinet | Bound("cabinet") | Verified, p51 |
| `amp.variation` | AMP VARIATION (Shift+Selector) | missing | no: FxFlag::AmpVariation; host fxx_amp_variation_* | Bound("fxx_amp_variation_{n}") | Verified, p51 |
| `amp.bass` | EQ BASS | full | yes | Bound("eq_bass") | Verified, p51 |
| `amp.mid` | EQ MID | full | yes | Bound("eq_mid") | Verified, p51 |
| `amp.mid_freq` | EQ MID FREQ | missing | no: FxFloat::EqMidFreq; host fxx_eq_mid_freq_* | Bound("fxx_eq_mid_freq_{n}") | Verified, p51 |
| `amp.treble` | EQ TREBLE | full | yes | Bound("eq_treble") | Verified, p51 |
| `amp.res` | FILTER RES | missing | no: FxFloat::FilterRes; host fxx_filter_res_* | Bound("fxx_filter_res_{n}") | Assumed, p52 |
| `amp.filter` | FILTER LP24/HP24 | missing | no: FxEdit::Cabinet (LP24/HP24); host fxsel_cabinet_* | Bound("fxsel_cabinet_{n}") | Verified, p52 |
| `amp.to_rotary` | TO ROTARY | missing | no: FxEdit::Cabinet (ToRotary); host fxsel_cabinet_* | Bound("fxsel_cabinet_{n}") | Verified, p52 |
| `comp.on` | COMP ON | full | yes | Bound("comp_on") | Verified, p52 |
| `comp.global` | GLOBAL (Shift+On) | partial | partly: Only via Glb tab (all three units together) | Bound("fxy_glob_comp_{n}") | Verified, p48 |
| `comp.amount` | COMP AMOUNT | full | yes | Bound("comp_amt") | Verified, p52 |
| `comp.fast` | FAST (Shift+Amount) | full | yes | Bound("comp_fast") | Verified, p52 |
| `reverb.on` | REVERB ON | full | yes | Bound("ui:fx.reverb_on") | Verified, p52 |
| `reverb.global` | GLOBAL (Shift+On) | partial | partly: Only via Glb tab (all three units together) | Bound("fxy_glob_rev_{n}") | Verified, p52 |
| `reverb.type` | REVERB TYPE (6) | full | yes | Bound("rev_model") | Verified, p52 |
| `reverb.variation` | VARIATION / CHORALE (Shift+Selector) | full | yes | Bound("fxz_rev_var_{n}") | Verified, p52 |
| `reverb.dry_wet` | REVERB DRY/WET | full | yes | Bound("rev_mix") | Verified, p52 |
| `reverb.bright_dark` | BRIGHT / DARK | full | yes | Bound("rev_color") | Assumed, p53 |

## Keybed

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `keybed.keys` | 88 KEYS (Hammer Action) | partial | partly: Only C2-C6 (49 keys) of 88; also PC keyboard; collapsible | UiOnly("notes enter through the engine MIDI path") | Assumed, p15 |
| `keybed.split_leds` | SPLIT POSITION LEDs (3, green) | partial | partly: Zone rail shows 4 equal-width zones when split on; does not mark actual split positions on the keys | UiOnly("green LEDs above the keyboard mark active split points") | Verified, p15 |

## Menu

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `menu:system.1.memory_protect` | Memory Protect | partial | partly: toggle flips and persists, but nothing in the Modern UI reads memory_protect(); save/store is never blocked; UiOnly in model | UiOnly("stores are never blocked in the plugin; the host owns persistence") | Verified, p57 |
| `menu:system.2.transpose` | Global Transpose | full | yes | Bound("sys_transpose") | Verified, p57 |
| `menu:system.3.fine_tune` | Fine Tune | full | yes | Bound("sys_fine_tune") | Verified, p57 |
| `menu:system.4.led_intensity` | LED Intensity | partial | partly: selectable, no effect (UiOnly: panel lighting); no engine/host param | UiOnly("panel lighting only") | Verified, p57 |
| `menu:system.5.reset_all` | Reset | full | yes | UiOnly("panel action; resets menu values to the defaults of this model") | Verified, p57 |
| `menu:system.6.version_info` | Version / HW | partial | partly: Version/HW dropdown only; no version or model info is shown; UiOnly | UiOnly("read-only information") | Verified, p57 |
| `menu:sound.1.program_levels` | Program Levels | full | yes | Bound("prog_level_db") | Assumed, p58 |
| `menu:sound.2.piano_pedal_noise` | Piano Pedal Noise Level | full | yes | Bound("sys_piano_noise_db") | Verified, p58 |
| `menu:sound.3.piano_string_res` | Piano String Res Level | full | yes | Bound("sys_piano_res_db") | Verified, p58 |
| `menu:sound.4.organ_trigger_point` | Organ Keyboard Trig | full | yes | Bound("engine:organ_trigger.point") | Verified, p58 |
| `menu:sound.5.b3_tonewheel_mode` | B3 Organ Tone-Wheel | full | yes | Bound("sys_tonewheel") | Empirical, p58 |
| `menu:sound.6.b3_click_level` | B3 Organ Click Level | full | yes | Bound("sys_click_high") | Verified, p58 |
| `menu:sound.7.rotary_bass_horn` | Rotary Bass/Horn level | full | yes | Bound("sys_rotary_balance") | Verified, p58 |
| `menu:sound.8.rotary_rotor_speed` | Rotary Rotor Speed | full | yes | Bound("sys_rotor_speed") | Verified, p58 |
| `menu:sound.9.rotary_rotor_acc` | Rotary Rotor Acc. | full | yes | Bound("sys_rotor_acc") | Verified, p58 |
| `menu:sound.10.rotary_horn_speed` | Rotary Horn Speed | full | yes | Bound("sys_horn_speed") | Verified, p58 |
| `menu:sound.11.rotary_horn_acc` | Rotary Horn Acc. | full | yes | Bound("sys_horn_acc") | Verified, p58 |
| `menu:organize.1.location` | Program location | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("location pointer of the Organize page; the PROGRAM dial moves it") | Verified, p45 |
| `menu:organize.1.swap` | Swap | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory program library (nord_core::library_ops), no engine parameter") | Verified, p45 |
| `menu:organize.1.move` | Move | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory program library (nord_core::library_ops), no engine parameter") | Verified, p45 |
| `menu:organize.1.ok` | Ok | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory program library (nord_core::library_ops), no engine parameter") | Verified, p46 |
| `menu:organize.1.undo` | Undo | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory program library (nord_core::library_ops), no engine parameter") | Verified, p46 |
| `menu:organize.2.location` | Preset location | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("location pointer of the Preset Organize page; the PROGRAM dial moves it") | Assumed, p45 |
| `menu:organize.2.section` | Preset section | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("chooses which Preset Library section the page organizes; Shift + PROGRAM dial") | Assumed, p45 |
| `menu:organize.2.swap` | Swap | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory preset library of the opened backup (nord_core::library_ops), no engine parameter") | Assumed, p45 |
| `menu:organize.2.move` | Move | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory preset library of the opened backup (nord_core::library_ops), no engine parameter") | Assumed, p45 |
| `menu:organize.2.ok` | Ok | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory preset library of the opened backup (nord_core::library_ops), no engine parameter") | Assumed, p46 |
| `menu:organize.2.undo` | Undo | partial | partly: drawn as disabled 'Not available yet'; no Swap/Move/Ok/Undo/location/section in Modern UI; UiOnly by design (nord_core::library_ops), no engine param needed | UiOnly("acts on the in-memory preset library of the opened backup (nord_core::library_ops), no engine parameter") | Assumed, p46 |
| `menu:aux_kb.1.enable` | Aux Keyboard Enable | full | yes | Bound("auxkb_enable") | Verified, p58 |
| `menu:aux_kb.2.organ` | Organ | full | yes | Bound("auxkb_organ") | Verified, p58 |
| `menu:aux_kb.2.piano` | Piano | full | yes | Bound("auxkb_piano") | Verified, p58 |
| `menu:aux_kb.2.synth` | Synth | full | yes | Bound("auxkb_synth") | Verified, p58 |
| `menu:aux_kb.3.curve` | Keyboard Curve | full | yes | Bound("auxkb_curve") | Verified, p58 |
| `menu:output.1.routing_mode` | Output Routing Mode | full | yes | Bound("engine:output_routing.mode") | Verified, p59 |
| `menu:output.2.bus_main` | Main | full | yes | Bound("engine:output_routing.bus_outputs") | Verified, p59 |
| `menu:output.2.bus_sub1` | Sub I | full | yes | Bound("engine:output_routing.bus_outputs") | Verified, p59 |
| `menu:output.2.bus_sub2` | Sub II | full | yes | Bound("engine:output_routing.bus_outputs") | Verified, p59 |
| `menu:output.2.bus_sub3` | Sub III | full | yes | Bound("engine:output_routing.bus_outputs") | Verified, p59 |
| `menu:output.2.mono` | Mono Output | full | yes | Bound("sys_mono") | Assumed, p59 |
| `menu:output.3.organ_out` | Organ (Global) | full | yes | Bound("engine:output_routing.global_out") | Assumed, p59 |
| `menu:output.3.organ_bus` | Organ (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.3.rotary_out` | Rotary (Global) | full | yes | Bound("engine:output_routing.global_out") | Verified, p59 |
| `menu:output.3.rotary_bus` | Rotary (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.4.piano_a_out` | Piano A (Global) | full | yes | Bound("engine:output_routing.global_out") | Assumed, p59 |
| `menu:output.4.piano_a_bus` | Piano A (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.4.piano_b_out` | Piano B (Global) | full | yes | Bound("engine:output_routing.global_out") | Verified, p59 |
| `menu:output.4.piano_b_bus` | Piano B (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.5.synth_a_out` | Synth A (Global) | full | yes | Bound("engine:output_routing.global_out") | Assumed, p59 |
| `menu:output.5.synth_a_bus` | Synth A (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.5.synth_b_out` | Synth B (Global) | full | yes | Bound("engine:output_routing.global_out") | Verified, p59 |
| `menu:output.5.synth_b_bus` | Synth B (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.5.synth_c_out` | Synth C (Global) | full | yes | Bound("engine:output_routing.global_out") | Verified, p59 |
| `menu:output.5.synth_c_bus` | Synth C (Per Program) | full | yes | Bound("engine:output_routing.bus") | Verified, p59 |
| `menu:output.6.show_outputs` | Out (show physical outputs) | partial | partly: drawn as disabled 'Not available yet'; UiOnly panel action (the tab already lists every page) | UiOnly("display toggle; the overview edits the settings of pages 3-5") | Verified, p59 |
| `menu:pedal.1.ctrl_type` | Type | partial | partly: selectable, sends an edit the engine ignores; UiOnly (jack electrical type), no engine/host param | UiOnly("jack electrical type; the host sends normalised values") | Verified, p60 |
| `menu:pedal.1.ctrl_func` | Func | full | yes | Bound("ped_ctrl_func") | Verified, p60 |
| `menu:pedal.1.ctrl_gain` | Gain | full | yes | Bound("ped_ctrl_gain") | Assumed, p60 |
| `menu:pedal.2.swell_type` | Type | partial | partly: selectable, sends an edit the engine ignores; UiOnly (jack electrical type), no engine/host param | UiOnly("jack electrical type; the host sends normalised values") | Verified, p60 |
| `menu:pedal.2.swell_func` | Func | full | yes | Bound("ped_swell_func") | Verified, p60 |
| `menu:pedal.2.swell_gain` | Gain | full | yes | Bound("ped_swell_gain") | Assumed, p60 |
| `menu:pedal.3.sustain_type` | Type | full | yes | Bound("engine:pedals.triple.sustain_type") | Verified, p60 |
| `menu:pedal.3.left` | Left | full | yes | Bound("engine:pedals.triple.funcs") | Verified, p60 |
| `menu:pedal.3.middle` | Mid | full | yes | Bound("engine:pedals.triple.funcs") | Verified, p60 |
| `menu:pedal.3.right` | Right | full | yes | Bound("ped_right") | Verified, p60 |
| `menu:pedal.4.left` | Left | full | yes | Bound("engine:pedals.triple.funcs") | Verified, p60 |
| `menu:pedal.4.middle` | Middle | full | yes | Bound("engine:pedals.triple.funcs") | Verified, p60 |
| `menu:pedal.4.right` | Right | full | yes | Bound("ped_right") | Verified, p60 |
| `menu:pedal.5.rotor_type` | Type | partial | partly: selectable, sends an edit the engine ignores; UiOnly (jack electrical type), no engine/host param | UiOnly("jack electrical type; the host sends normalised values") | Verified, p61 |
| `menu:pedal.5.rotor_func` | Func | full | yes | Bound("ped_rotor_func") | Verified, p61 |
| `menu:pedal.6.fs_type` | Type | partial | partly: selectable, sends an edit the engine ignores; UiOnly (jack electrical type), no engine/host param | UiOnly("jack electrical type; the host sends normalised values") | Assumed, p61 |
| `menu:pedal.6.fs_a` | Sw A | full | yes | Bound("ped_foot_func") | Assumed, p61 |
| `menu:pedal.6.fs_b` | Sw B | full | yes | Bound("engine:pedals.foot_switch_b") | Assumed, p61 |
| `menu:pedal.7.focus` | Focus a pedal setting | partial | partly: drawn as disabled 'Not available yet'; UiOnly panel action (the tab already lists every page) | UiOnly("the overview edits the settings of pages 1-6") | Verified, p61 |
| `menu:midi.1.local_control` | Local Control | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it; not persisted by design | Bound("engine:midi_menu.local_control") | Verified, p61 |
| `menu:midi.2.global_channel` | Global Channel | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:global_midi_channel") | Verified, p61 |
| `menu:midi.2.aux_channel` | Aux Keyboard Channel | full | yes | Bound("auxkb_channel") | Verified, p61 |
| `menu:midi.3.organ_a` | Organ A | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p61 |
| `menu:midi.3.organ_b` | Organ B | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p62 |
| `menu:midi.3.organ_sect` | Sect On | full | yes | Bound("engine:midi_menu.sect_on") | Verified, p62 |
| `menu:midi.4.piano_a` | Piano A | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p62 |
| `menu:midi.4.piano_b` | Piano B | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p62 |
| `menu:midi.4.piano_sect` | Sect On | full | yes | Bound("engine:midi_menu.sect_on") | Verified, p62 |
| `menu:midi.5.synth_a` | Synth A | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p62 |
| `menu:midi.5.synth_b` | Synth B | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p62 |
| `menu:midi.5.synth_c` | Synth C | partial | partly: works in standalone (engine edit); in the plugin it sends nothing: no host param (menu_ui_only.rs), engine supports it | Bound("engine:layer_midi_channels") | Verified, p62 |
| `menu:midi.5.synth_sect` | Sect On | full | yes | Bound("engine:midi_menu.sect_on") | Verified, p62 |
| `menu:midi.6.extern_a` | Extern A | full | yes | Bound("engine:extern_out.layers.channel") | Verified, p62 |
| `menu:midi.6.extern_b` | Extern B | full | yes | Bound("engine:extern_out.layers.channel") | Verified, p62 |
| `menu:midi.6.extern_c` | Extern C | full | yes | Bound("engine:extern_out.layers.channel") | Verified, p62 |
| `menu:midi.7.type` | Control Change Type | full | yes | Bound("engine:midi_menu.nrpn") | Verified, p62 |
| `menu:midi.7.ctrl` | Control Change Mode | full | yes | Bound("engine:midi_menu.ctrl") | Assumed, p63 |
| `menu:midi.7.dev` | Device Change Mode | full | yes | Bound("engine:midi_menu.dev") | Verified, p63 |
| `menu:midi.8.pc` | PC | full | yes | Bound("engine:midi_menu.pc") | Verified, p63 |
| `menu:midi.8.pc_ext` | PC Ext | full | yes | Bound("engine:midi_menu.pc_ext") | Verified, p63 |
| `menu:midi.9.transpose_at` | Transpose MIDI at | full | yes | Bound("engine:midi_menu.transpose_at") | Verified, p63 |
| `menu:midi.10.focus` | Focus a MIDI setting | partial | partly: drawn as disabled 'Not available yet'; UiOnly panel action (the tab already lists every page) | UiOnly("the overview edits the settings of pages 1-9") | Verified, p63 |
| `menu:extern.1.echo_global` | Echo Global to Extern Ch | full | yes | Bound("engine:extern_menu.echo_global") | Assumed, p63 |
| `menu:extern.2.velocity_a` | Keyboard Velocity A | full | yes | Bound("engine:extern_menu.velocity") | Verified, p63 |
| `menu:extern.2.velocity_b` | Keyboard Velocity B | full | yes | Bound("engine:extern_menu.velocity") | Verified, p63 |
| `menu:extern.2.velocity_c` | Keyboard Velocity C | full | yes | Bound("engine:extern_menu.velocity") | Verified, p63 |
| `menu:extern.3.bank_msb_a` | Program Change MSB A | full | yes | Bound("engine:extern_out.layers.bank_msb") | Verified, p64 |
| `menu:extern.3.bank_msb_b` | Program Change MSB B | full | yes | Bound("engine:extern_out.layers.bank_msb") | Verified, p64 |
| `menu:extern.3.bank_msb_c` | Program Change MSB C | full | yes | Bound("engine:extern_out.layers.bank_msb") | Verified, p64 |
| `menu:extern.4.bank_lsb_a` | Program Change LSB A | full | yes | Bound("engine:extern_out.layers.bank_lsb") | Verified, p64 |
| `menu:extern.4.bank_lsb_b` | Program Change LSB B | full | yes | Bound("engine:extern_out.layers.bank_lsb") | Verified, p64 |
| `menu:extern.4.bank_lsb_c` | Program Change LSB C | full | yes | Bound("engine:extern_out.layers.bank_lsb") | Verified, p64 |
| `menu:extern.5.program_a` | PC A | full | yes | Bound("engine:extern_out.layers.program") | Verified, p64 |
| `menu:extern.5.program_b` | PC B | full | yes | Bound("engine:extern_out.layers.program") | Verified, p64 |
| `menu:extern.5.program_c` | PC C | full | yes | Bound("engine:extern_out.layers.program") | Verified, p64 |
| `menu:extern.6.cc1_a` | MIDI CC #1 A | full | yes | Bound("engine:extern_out.layers.cc_numbers") | Verified, p64 |
| `menu:extern.6.cc1_b` | MIDI CC #1 B | full | yes | Bound("engine:extern_out.layers.cc_numbers") | Verified, p64 |
| `menu:extern.6.cc1_c` | MIDI CC #1 C | full | yes | Bound("engine:extern_out.layers.cc_numbers") | Verified, p64 |
| `menu:extern.7.cc2_a` | MIDI CC #2 A | full | yes | Bound("engine:extern_out.layers.cc_numbers") | Verified, p64 |
| `menu:extern.7.cc2_b` | MIDI CC #2 B | full | yes | Bound("engine:extern_out.layers.cc_numbers") | Verified, p64 |
| `menu:extern.7.cc2_c` | MIDI CC #2 C | full | yes | Bound("engine:extern_out.layers.cc_numbers") | Verified, p64 |
| `menu:extern.8.mod_wheel_a` | Mod Wheel A | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.8.mod_wheel_b` | Mod Wheel B | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.8.mod_wheel_c` | Mod Wheel C | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.9.aftertouch_a` | Aftertouch A | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.9.aftertouch_b` | Aftertouch B | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.9.aftertouch_c` | Aftertouch C | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.10.control_pedal_a` | Control Pedal A | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.10.control_pedal_b` | Control Pedal B | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.10.control_pedal_c` | Control Pedal C | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.11.swell_pedal_a` | Swell Pedal A | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.11.swell_pedal_b` | Swell Pedal B | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.11.swell_pedal_c` | Swell Pedal C | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.12.volume_pedal_a` | Volume Pedal A | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.12.volume_pedal_b` | Volume Pedal B | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.12.volume_pedal_c` | Volume Pedal C | full | yes | Bound("engine:extern_menu.devices") | Assumed, p64 |
| `menu:extern.13.send_on_load_a` | Send On Load A | full | yes | Bound("engine:extern_out.layers.send_on_load") | Verified, p64 |
| `menu:extern.13.send_on_load_b` | Send On Load B | full | yes | Bound("engine:extern_out.layers.send_on_load") | Verified, p64 |
| `menu:extern.13.send_on_load_c` | Send On Load C | full | yes | Bound("engine:extern_out.layers.send_on_load") | Verified, p64 |

## Synth dial

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `dial:waveform.analog:0:TYPE` | TYPE | full | yes | synth_dials page waveform.analog dial 0 | Verified, p28-37, p46-47 |
| `dial:waveform.analog:1:CAT` | CAT | missing | no: engine SynthParam::Waveform/WavetableIndex/FmRatio | synth_dials page waveform.analog dial 1 | Verified, p28-37, p46-47 |
| `dial:waveform.analog:2:WAVE` | WAVE | missing | no: engine SynthParam::Waveform/WavetableIndex/FmRatio | synth_dials page waveform.analog dial 2 | Verified, p28-37, p46-47 |
| `dial:waveform.sample:0:BRIGHT` | BRIGHT | missing | no: engine SynthParam::SampleTimbre | synth_dials page waveform.sample dial 0 | Verified, p28-37, p46-47 |
| `dial:waveform.sample:1:CAT` | CAT | full | yes | synth_dials page waveform.sample dial 1 | Verified, p28-37, p46-47 |
| `dial:waveform.sample:2:SAMPLE` | SAMPLE | full | yes | synth_dials page waveform.sample dial 2 | Verified, p28-37, p46-47 |
| `dial:filter_type:0:TYPE` | TYPE | full | yes | synth_dials page filter_type dial 0 | Verified, p28-37, p46-47 |
| `dial:filter_type:1:KBD TRK` | KBD TRK | missing | no: engine SynthParam::KbTrack, host synthx_kb_track_{n} | synth_dials page filter_type dial 1 | Verified, p28-37, p46-47 |
| `dial:filter_type:2:DRIVE` | DRIVE | full | yes | synth_dials page filter_type dial 2 | Verified, p28-37, p46-47 |
| `dial:env_osc:0:ATTACK` | ATTACK | partial | partly: capped at 1 s | synth_dials page env_osc dial 0 | Verified, p28-37, p46-47 |
| `dial:env_osc:1:DECAY` | DECAY | partial | partly: capped at 1 s | synth_dials page env_osc dial 1 | Verified, p28-37, p46-47 |
| `dial:env_osc:2:RELEASE` | RELEASE | missing | no: engine SynthParam::OscEnvRelease | synth_dials page env_osc dial 2 | Verified, p28-37, p46-47 |
| `dial:env_filter:0:ATTACK` | ATTACK | missing | no: engine SynthParam::FilterEnvAttack | synth_dials page env_filter dial 0 | Verified, p28-37, p46-47 |
| `dial:env_filter:1:DECAY` | DECAY | missing | no: engine SynthParam::FilterEnvDecay | synth_dials page env_filter dial 1 | Verified, p28-37, p46-47 |
| `dial:env_filter:2:RELEASE` | RELEASE | missing | no: engine SynthParam::FilterEnvRelease | synth_dials page env_filter dial 2 | Verified, p28-37, p46-47 |
| `dial:env_amp:0:ATTACK` | ATTACK | partial | partly: capped at 1 s | synth_dials page env_amp dial 0 | Verified, p28-37, p46-47 |
| `dial:env_amp:1:DECAY` | DECAY | partial | partly: capped at 1 s | synth_dials page env_amp dial 1 | Verified, p28-37, p46-47 |
| `dial:env_amp:2:RELEASE` | RELEASE | partial | partly: capped at 1 s | synth_dials page env_amp dial 2 | Verified, p28-37, p46-47 |
| `dial:lfo_wave:0:WAVE` | WAVE | partial | partly: SawDown not offered | synth_dials page lfo_wave dial 0 | Verified, p28-37, p46-47 |
| `dial:arp.1:0:PAGE` | PAGE | missing | no: no arp menu pages (UI navigation only) | synth_dials page arp.1 dial 0 | Verified, p28-37, p46-47 |
| `dial:arp.1:1:DIRECTION` | DIRECTION | missing | no: engine SynthParam::ArpMode/ArpDirection, host synthm_arp_mode_{n} | synth_dials page arp.1 dial 1 | Verified, p28-37, p46-47 |
| `dial:arp.1:2:ZIG ZAG` | ZIG ZAG | missing | no: engine PatternParam::Zigzag, host synthp_zigzag | synth_dials page arp.1 dial 2 | Verified, p28-37, p46-47 |
| `dial:arp.2:0:PAGE` | PAGE | missing | no: no arp menu pages (UI navigation only) | synth_dials page arp.2 dial 0 | Verified, p28-37, p46-47 |
| `dial:arp.2:1:PRESET` | PRESET | full | yes | synth_dials page arp.2 dial 1 | Verified, p28-37, p46-47 |
| `dial:arp.2:2:LENGTH` | LENGTH | missing | no: engine PatternParam::Len, host synthp_pat_len_{n}; steps past length disabled | synth_dials page arp.2 dial 2 | Verified, p28-37, p46-47 |
| `dial:arp.3:0:PAGE` | PAGE | missing | no: no arp menu pages (UI navigation only) | synth_dials page arp.3 dial 0 | Verified, p28-37, p46-47 |
| `dial:arp.3:1:POSITION` | POSITION | full | yes | synth_dials page arp.3 dial 1 | Verified, p28-37, p46-47 |
| `dial:arp.3:2:GATE` | GATE | full | yes | synth_dials page arp.3 dial 2 | Verified, p28-37, p46-47 |
| `dial:arp.4:0:PAGE` | PAGE | missing | no: no arp menu pages (UI navigation only) | synth_dials page arp.4 dial 0 | Verified, p28-37, p46-47 |
| `dial:arp.4:1:POSITION` | POSITION | missing | no: no accent step editor | synth_dials page arp.4 dial 1 | Verified, p28-37, p46-47 |
| `dial:arp.4:2:ACCENT` | ACCENT | missing | no: engine PatternParam::Accent, host synthp_step_accent_ | synth_dials page arp.4 dial 2 | Verified, p28-37, p46-47 |
| `dial:arp.5:0:PAGE` | PAGE | missing | no: no arp menu pages (UI navigation only) | synth_dials page arp.5 dial 0 | Verified, p28-37, p46-47 |
| `dial:arp.5:1:POSITION` | POSITION | missing | no: no pan step editor | synth_dials page arp.5 dial 1 | Verified, p28-37, p46-47 |
| `dial:arp.5:2:PAN` | PAN | missing | no: engine PatternParam::Pan, host synthp_step_pan_ | synth_dials page arp.5 dial 2 | Verified, p28-37, p46-47 |
| `dial:vibrato:0:RATE` | RATE | missing | no: engine SynthParam::VibratoRate, host synthm_vib_rate_{n} | synth_dials page vibrato dial 0 | Verified, p28-37, p46-47 |
| `dial:vibrato:1:AMOUNT` | AMOUNT | missing | no: engine SynthParam::VibratoDepth, host synthm_vib_depth_{n} | synth_dials page vibrato dial 1 | Verified, p28-37, p46-47 |
| `dial:vibrato:2:DLY TIME` | DLY TIME | missing | no: engine SynthParam::VibratoDelay, host synthm_vib_delay_{n} | synth_dials page vibrato dial 2 | Verified, p28-37, p46-47 |
| `dial:pitch_smp.analog:0:PITCH` | PITCH | missing | no: engine SynthParam::PitchCents | synth_dials page pitch_smp.analog dial 0 | Verified, p28-37, p46-47 |
| `dial:pitch_smp.analog:1:FINE` | FINE | missing | no: engine SynthParam::PitchCents | synth_dials page pitch_smp.analog dial 1 | Verified, p28-37, p46-47 |
| `dial:pitch_smp.sample:0:PITCH` | PITCH | missing | no: engine SynthParam::PitchCents | synth_dials page pitch_smp.sample dial 0 | Verified, p28-37, p46-47 |
| `dial:pitch_smp.sample:1:FINE` | FINE | missing | no: engine SynthParam::PitchCents | synth_dials page pitch_smp.sample dial 1 | Verified, p28-37, p46-47 |
| `dial:pitch_smp.sample:2:SAMPLE OPT` | SAMPLE OPT | missing | no: engine SynthParam::SampleDynamics | synth_dials page pitch_smp.sample dial 2 | Verified, p28-37, p46-47 |
| `dial:extern:0:CC VAL 1` | CC VAL 1 | missing | no: engine SynthEdit::ExternCc, host midix_cv1_{n} | synth_dials page extern dial 0 | Verified, p28-37, p46-47 |
| `dial:extern:1:CC VAL 2` | CC VAL 2 | missing | no: engine SynthEdit::ExternCc, host midix_cv2_{n} | synth_dials page extern dial 1 | Verified, p28-37, p46-47 |
| `dial:extern:2:PROGRAM` | PROGRAM | missing | no: engine SynthEdit::ExternProgram, host midix_prg_{n} | synth_dials page extern dial 2 | Verified, p28-37, p46-47 |

## Inventory gap

| Control | Label | In UI | Wired | Binding | Law source |
|---|---|---|---|---|---|
| `gap:synth.filter.on` | Synth Filter ON button | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p16-17 |
| `gap:mst_clk.kb_sync` | Master Clock page: keyboard sync Off/On/Soft | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p40 |
| `gap:mst_clk.tempo_page` | Hold TAP/SET: tempo page | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p40 |
| `gap:split.page` | Hold SPLIT: Keyboard Split screen | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p39 |
| `gap:split.point.note` | Split point note per Low/Mid/High | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p39 |
| `gap:split.point.xfade` | Split crossfade per point | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p39 |
| `gap:transp.value` | Hold TRANSP and turn dial | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p40 |
| `gap:section.layer_off_hold` | Hold a Layer button to turn it off | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p14, 18, 23, 27 |
| `gap:synth.keep_edits` | Hold WAVEFORM and turn the sample dial | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p28 |
| `gap:synth.pstick_range_hold` | Hold PSTICK/RNG: range list | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p28 |
| `gap:mst_clk.leds` | MST CLK LEDs (Arp, LFO, Delay, Mod 1) | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p17 |
| `gap:morph.leds` | Green Morph LEDs on morphable knobs | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p11, 39, 53 |
| `gap:amp.drive_led` | Drive LED | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p51 |
| `gap:keybed.aftertouch` | Keyboard aftertouch | missing | no: Not in nord-panel inventory yet | not in inventory | manual only, p38, 56 |

## Other differences from the manual

| Finding | Page |
|---|---|
| Rotary Global and Per Program output choices lack the arrow (follow Organ) option | p59 |
| Organ B, Piano B and Synth B / C MIDI channels lack the arrow option | p62 |
| Section ON hold turns the other two Sections off; the inventory calls it a temporary monitor mode | p18, p23, p27 |
| `comp.amount` and `synth.filter.env_amt` are marked morphable; the manual morph list omits them | p39 |
| `rotary.angle` (mic separation) is not in the manual (already `Assumed`) | p53 |
| Page numbers: `midi.7` to `midi.10` items are on p62, not p63; `extern.3` to `extern.13` are on p63, not p64 | p62, p63 |
| Rear panel jacks (pedals, outputs, MIDI, USB) are not in the inventory, which covers the front panel | p66, p67 |

## Implications

The inventory bindings (`Bound` 208, `Unsupported` 0) overstate what a user can reach: many `ui:` and host bound controls have no widget in the Modern UI.

## Follow-ups

- One change per section (effects, synth, organ, piano, program / split / morph, extern, system menus) removes lines from `tools/control-baseline.txt`.
- Add the inventory gaps to `crates/nord-panel` after the open inventory change (#1784) lands.
