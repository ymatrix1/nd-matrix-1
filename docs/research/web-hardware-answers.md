# Research: what public web sources answer about the items that still need hardware

- **Checked date:** 2026-12-24
- **Question:** can manuals, release notes, vendor files or third-party work replace any of the hardware checks in [OPEN-QUESTIONS](../OPEN-QUESTIONS.md), [audio-remaining](audio-remaining.md) (rows marked K) and the audible `ASSUMED` / `EMPIRICAL` items? Nobody on the project has the keyboard.
- **Baseline:** `origin/main` at `e2dde56d2`. Already covered and not repeated: [manual-v16x-crosscheck](manual-v16x-crosscheck.md), [synth-scale-source-hunt](synth-scale-source-hunt.md), [reverb-tail-bands](reverb-tail-bands.md), [piano-pedal-noise-resonance](piano-pedal-noise-resonance.md), the video and lesson clips.

## Sources

| Id | Source | Kind | Applies to Stage 4 |
|---|---|---|---|
| S4M | [Stage 4 User Manual v1.6x, edition N](https://www.nordkeyboards.com/wt/documents/951/Nord%20Stage%204%20User%20Manual%20v1.6X-Edition-N.pdf) | Official manual | Yes |
| S4H | [Stage 4 update history](https://www.nordkeyboards.com/update-history/nord-stage-4-update-history/) | Official release notes | Yes |
| S4F | [Stage 4 downloads](https://www.nordkeyboards.com/products/nord-stage-4/downloads/): factory restore [RevJ v1.46](https://assets.nordkeyboards.com/media/documents/JhgKNoap/Nord%20Stage%204%20Factory%20Restore%20RevJ%20v1.46.ns4b) and RevK v1.66 | Official files | Yes |
| S3M | [Stage 3 User Manual v2.6x, edition N](https://www.nordkeyboards.com/wt/documents/52/Nord%20Stage%203%20English%20User%20Manual%20v2.6x%20Edition%20N.pdf) | Official manual | Only by inference |
| NL4 | [Nord Lead 4 specifications](https://www.nordkeyboards.com/legacy-products/nord-lead-4/specifications/) | Official spec | Only by inference |
| W2M | [Wave 2 User Manual v1.2X, edition G](https://www.nordkeyboards.com/wt/documents/82/Nord%20Wave%202%20English%20User%20Manual%20v1.2X%20Edition%20G.pdf) | Official manual | Only by inference |
| NS3V | [ns3-program-viewer](https://github.com/Chris55/ns3-program-viewer), commit `55105f4` | Third-party transcription of Stage 3 display values | Only by inference |

Not available:

- The Nord User Forum refused automated fetching (403), so no thread was read. Search result snippets were not used as evidence.
- Sound On Sound answered 410 to `curl`. One [Stage 4 review](https://www.soundonsound.com/reviews/clavia-nord-stage-4-88) was readable through another fetch tool. It has no measurement of an open item.
- patents.justia.com answered 403.
- No Stage 4 service manual or separate sound manual was found.
- No audio or video was downloaded.

## Findings, ranked by audible effect

| # | Item | Result | Statement | Source and strength |
|---|---|---|---|---|
| 1 | Pitch stick range entries `-12`, `-24` (D348, `ASSUMED` "inverted stick") | **Narrowed** | The Stage 3 synth range list is 1, 2, 3, 4, 5, 7, 10, 12, then `+2/-12` and `+2/-24`: stick up +2, stick down 12 or 24. Nord Lead 4 also offers 2 up with 12 or 24 down. S4M p.28 only says semitone steps | S3M (synth pitch stick range, Sound menu item 4), NL4. Official, not Stage 4 |
| 2 | OQ54, pedal of the Wah PED variation | **Answered** (pedal part) | An expression pedal on Ctrl Ped. With no pedal connected the Rate knob sets the static filter position. With a pedal, the pedal sets it. Rate can still be morphed | S4M p.49. Official |
| 3 | Pedal of the Pump PED variation ([midi-and-control](../specs/midi-and-control.md) row "Pump", Open) | **Answered** | Left or middle Triple Pedal, or any pedal on the Foot Switch jack. S4M also lists CC 87 as "Mod 1 Pump Pedal" | S4M p.49, p.60 and MIDI list. Official |
| 4 | OQ65, Master Clock KB Sync | **Already covered** (not counted) | Off / On / Soft, the quarter-note rule and the external clock override are already in [manual-v16x-crosscheck](manual-v16x-crosscheck.md) and the OQ65 row. Kept here only for row 5 and the code check below. OQ65 still asks for the tempo range and a KB Sync / MIDI clock check | S4M p.40. Official |
| 5 | OQ36, panel names of stored values 1 and 2 | **Narrowed** | Inference: 2 = On, 1 = Soft. Value 2 restarted and value 1 did not in [pump-clock-boot-pools](pump-clock-boot-pools.md) s2, where keys were released for only 100 harness ticks, far less than a quarter note | S4M p.40 plus our LLE run |
| 6 | OQ56, A:41 and A:45 in the video | **Answered** | The RevJ v1.46 factory restore holds `Bright Imperial` in Bank A location 24 (A:41) and `Hybrid Brass II` in location 28 (A:45), read from their CBIN headers. In RevK v1.66 those two locations hold `Astoria Grand` and `Supreme Mdrn Whl`. So the names and slots in the video match RevJ. That the video keyboard had this older set loaded is an inference | S4F: zip directory and the two program entries read by range request; `ns4 inspect`. Official files. The Program Banks Rev H zip directory lists neither name |
| 7 | OQ44, `Soft+Treble` in v1.68 | **Narrowed** | v1.68 notes: Clavinet Timbre hints "were not entirely correct" and were fixed. This matches the v1.66 pop-up mismatch in [piano-timbre-gain](piano-timbre-gain.md) s9. No format change is listed; that is not proof of none | S4H. Official. NS3V names `Soft+Treble` for Stage 3 bits 0 and 1 |
| 8 | OQ13, pot behaviour after program load | **Narrowed** | Turning a knob makes the value snap to the knob position (no pick-up). LED segments, double tap and poll step: nothing | S4M p.11. Official |
| 9 | Synth level law ([audio-remaining](audio-remaining.md) row 1, fader taper) | **Narrowed** (corroboration) | The Stage 3 display dB table equals `40 log10(v / 127)` on all 127 non-zero entries, max difference 0.16 dB, that is `(v / 127)^2` (D87) | NS3V `nord-mapping.js`. Third party, Stage 3 display, not a signal measurement |

Count of the items above: **3 answered** (rows 2, 3, 6), **5 narrowed** (rows 1, 5, 7, 8, 9). Row 4 was already known and is not counted.

## Code and data checks

Factory programs: `ns4 inspect` and a bit reader over the 384 programs of the RevK v1.66 restore (bit positions from `cbin/program_perf.rs`).

| Finding | Check | Tag |
|---|---|---|
| Row 1 | 13 Synth layers in 7 programs store range index 8 or 9, all with PSTICK on: `4 Osc Funk Bass`, `Filter Bank Ld`, `Q and A`, `Allround Lead`, `Dance Lead`, `Big White Scape`, `Topliner` | VERIFIED (file read) |
| Row 1 | The engine bends the whole range in reverse: stick up -12 or -24, stick down +12 or +24 (`engine/pedals.rs::apply_bend`). The inferred law is up +2, down -12 or -24. A program only loads its range with `--program-performance` (off by default); a user or host can also select these entries | VERIFIED (code read); the law itself is not verified for Stage 4 |
| Row 2 | `route_wah_pedal_chain` writes the Control Pedal value on program and preset load even when no pedal ever moved. The value then is 0, not the Rate knob position. In RevK v1.66, type 9 is stored by 2 programs (`Horizon Whl` on one effect unit, `LoFi Piano` on two) and by `Live 5`, all with Mod 1 off | VERIFIED (code and file read) |
| Row 3 | `PedalState::pump_value()` has no caller outside tests and CC 87 is not handled. A Pump PED unit runs from the stored rate or clock. 2 factory programs have it on (`B3 Jazz Split`, `Topliner`). The spec row is stale: it says the Pump type does not exist yet | VERIFIED (code and file read) |
| Rows 4, 5 | The engine restarts only on value 2, opt-in, and only the PUMP position. Soft is not modelled. 4 factory programs store 1 and 4 store 2 ([cbin-and-presets](../specs/cbin-and-presets.md)) | VERIFIED (code and spec read) |

## Nothing found

No statement or published measurement of the Stage 4 was found that closes these. A manual description that the project already uses does not count.

| # | Item | What was looked for and seen |
|---|---|---|
| 1 | Touch Heavy / Light, layer B level (row 4) | Curve names only |
| 2 | Reverb tails and wet level, FX rate defaults (row 7, OQ34) | No decay times or rates |
| 3 | Synth sustain pedal release under CC64 (row 8) | Nothing |
| 4 | B3 single note and percussion (row 9) | No decay times or dB steps for Nord. Vintage Hammond figures do not apply |
| 5 | Known-velocity synth clip (row 11) | Nothing |
| 6 | Piano level, organ against piano (row 12, section 2 row 3) | User opinion only |
| 7 | Synth filter separation and cutoff sweep (row 13) | Nothing |
| 8 | Init patch recording (row 14) | Nothing |
| 9 | Arpeggiator gate length (row 19, OQ32) | S4M: Gate sets envelope hardness. No length |
| 10 | WAVE program recording (row 20) | Nothing |
| 11 | Piano filters, mod wheel, pedal jack (row 22) | No curves |
| 12 | Vox J3 pedal position and attack (row 25, section 2 row 18) | Nothing |
| 13 | FM clip (section 2 row 10) | Nothing |
| 14 | SUPER width | Nothing |
| 15 | Dyn Comp and Soft Release amounts (row 26, OQ73) | S4M p.25 gives which sounds support them, already covered by the ARM read |
| 16 | LFO destinations, delay, key sync, flanger scales (OQ7) | W2M gives only the LFO rate range (0.03 to 523 Hz, Wave 2, the same synth engine per [synth-scale-source-hunt](synth-scale-source-hunt.md)), already VERIFIED on Stage 4 |
| 17 | Program Levels limits, B3 swell bleed, CC4 (OQ88) | S4M: Program Levels adjusts all Layer levels and needs a Store. B3 is never silent with swell closed. No numbers |
| 18 | Delay `FLAM` offset (OQ92) | Only the manual figure the question already quotes |
| 19 | Unison on samples (OQ80) | Only the manual text the question already quotes |
| 20 | Sample vibrato range (OQ81) | Range is per sample. No table |
| 21 | Stored `kSmpDynamic` values (OQ78) | S4M p.28 names Natural, No Dyn, Fast Atk. No mapping to 0..3 |
| 22 | Master Clock tempo range (OQ65) | Not in S4M or S4H |
| 23 | Arpeggiator HOLD under Master Clock (OQ39) | S4M: KB Sync per layer resets the clock. Nothing on HOLD |
| 24 | Preset id numbering (OQ27) | Only the manual screenshot already cited |
| 25 | Organ and Synth focus CCs (OQ63) | Names only in the MIDI list |
| 26 | Audio clock, DSP part numbers, keybed link (OQ45, OQ15, OQ52) | Nothing |
| 27 | Restoring a backup with new presets (OQ31) | Nothing |
| 28 | Glide times, rotor speeds and acceleration, output levels | Menu choice names only. A forum thread on glide range was not readable |

**Not searched:** items that are about firmware or emulator internals (for example OQ16, OQ18 to OQ22, OQ37, OQ41, OQ68, OQ70, OQ89).

## Stage 3 values that must not be carried over

NS3V has display tables for filter cutoff, envelope times, delay time, EQ and arpeggiator range. The Stage 3 synth is a different engine (Lead A1). Use them only as a plausibility check. Its cutoff steps of 12 knobs per octave agree with the Stage 4 firmware read (D102). Its arpeggiator range does not match Stage 4.

## Release notes that affect comparisons with recordings

A hardware recording is only comparable if its OS has the same behaviour. From S4H:

| OS | Audible change |
|---|---|
| v0.92 | Vox Sine/Saw drawbar balance |
| v0.94 | Rotary drive character, LFO triangle phase, piano Unison detune, upper-range pedal-down to pedal-up transition speed, sample tuning fix |
| v0.98 | Rotary Speaker level -3 dB |
| v1.04 | Stereo Vibe, sample Bright filter, Pedal Noise behaviour, outputs 1-2 phase |
| v1.30 | String release, Unison and round-robin rules, Rotary bass / horn balance |
| v1.52 | Vox treble range, Vox and Farfisa key onset |
| v1.60 | Global reverb moved after the faders and the rotary |
| v1.68 | Amp Sim / EQ Level and Drive after boot |

## Implications

- Row 1 is the largest likely audible error found: with program performance on, the engine may bend the wrong way on 7 factory programs. It can be settled without hardware.
- Rows 2 and 3 are code gaps with an official statement behind them.
- Row 6 makes the A:41 video clip renderable from a public vendor file.
- No published source replaces the recordings in the "Nothing found" table.

## Follow-ups

1. Run the ARM pitch bend on a Synth layer with range index 8 and 9, both stick directions ([arm-control-laws](arm-control-laws.md) s5 ran piano only). If the run shows the up +2 law, fix D348, `engine/pstick.rs` and [midi-and-control](../specs/midi-and-control.md) in a code PR.
   Cheaper lead, not verified (no firmware image here): read the whole strings at `bank0_CODE.bin@0x2D3479`. `tools/ns4_fw_choices.py` keeps only the number before `semi`, and the synthetic fixture in `tools/tests/test_ns4_fw_choices.py` puts `+2` and a non-ASCII byte before each one. The real strings may show a `+2/-12` label without any run. The fixture itself is not evidence.
2. Keep the Rate knob position for Wah PED until a pedal has moved; route the Pump pedal and CC 87 to Pump PED. ARM runs of type 9 and type 11 give the firmware behaviour.
3. Run `lle_pump_clock.py` with a release longer than a quarter note and values 1 and 2 (OQ36).
4. Done (2026-12-24, [bank-v146-video](bank-v146-video.md)): the RevJ v1.46 restore carries all 77 program names of the video.
5. Update the OQ54, OQ36, OQ56 and OQ44 rows in the PRs that act on them.
6. A person with a browser could read the Nord User Forum threads that automated fetching could not.
