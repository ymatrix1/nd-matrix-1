# Remaining work (definitive list, 2026-12-26)

- **Checked:** 2026-12-26, `main` @ `1d625845`, open PRs up to #1613.
- **Sources:** code under `crates/` and `tools/`; [audio-remaining](audio-remaining.md); [ROADMAP](../ROADMAP.md); [TECH_DEBT](../TECH_DEBT.md); [OPEN-QUESTIONS](../OPEN-QUESTIONS.md); [organ-census-2026-12-26](organ-census-2026-12-26.md), [census-worst-programs-1224](census-worst-programs-1224.md), [synth-census-1224-regressions](synth-census-1224-regressions.md), [feature-gap-census](feature-gap-census.md); every bean not completed; proposed decisions; open PRs and issues.
- **Method:** static (grep, file reads, `gh api`). Nothing was built or rendered. Numbers are quoted from the named notes, several of which predate recent merges.
- **Question:** what is still missing to finish the project, and who can do it?

Program counts are of the 384 factory programs and count programs that **use** a feature, not programs where the gap is audible. "-" means no count is recorded.

| Class | Meaning |
|---|---|
| CLOUD | Can be done now in a cloud session (OS update file and factory bank are public downloads, see `AGENTS.md`) |
| KEYBOARD | Needs a real Nord Stage 4 or its board |
| PC | Needs the owner's PC, DAW, local video clips or local files |
| OWNER | Needs an owner decision or account action |

## 0. Short answer

1. **Most of the known sound gain is already in open PRs** (section 1). Merging them is the largest single step.
2. **The full-sound ranking is stale** (it predates #1452, #1466, #1467, #1486, #1496, #1525, #1556). Run package W1 first.
3. **What is left in the cloud** is 16 packages that can start now (section 4) and 9 that wait for a PR (section 5).
4. **What cannot be finished in the cloud:** absolute level, filter and envelope depth, reverb tail, restore on hardware, DAW checks, legal and repository settings.

## 1. In flight (do not start these again)

| PR | State | Delivers | Waits for |
|---|---|---|---|
| #1595 | draft, conflicts | Five synth switches default (FM, unison sync, filter drive, LFO unipolar, stage3); about 115 synth-only programs (69 closer, 10 further) | rebase; owner "veto if" list |
| #1599 | draft, WIP, no description, conflicts | 48 voice shared pool by default (beans `jlyy`, `ofef`) | author; overlaps #1541, #1595 |
| #1541 | draft | A full 16-voice layer no longer cuts the new note | owner |
| #1558 | draft, conflicts | Program LFO follows Master Clock (7 programs) | owner (D22) |
| #1600 | draft | Default render independent of host rate (bean `7l7r`; one program still -3.03 dB at 44.1 kHz) | review of D1600 |
| #1568 | ready | Late first arp key, under the opt-in step law | merge |
| #1586, #1588, #1591, #1592 | draft stack, merge in this order | Volume ramp; compressor call rate (115); PUMP restart (4); delay feedback effects (63 to 65) | review; CI cancelled on #1591, #1592 |
| #1444 | draft, conflicts, Windows CI failed | Piano extra voice muted, harpsichord X shift | owner (estimated clip error 1.5 to 6.6 dB) |
| #1371 | draft, conflicts | Amp drive tables from the OS file (class C removal) | owner: Amp changes a lot without the OS file |
| #1602, #1577, #1427 | three overlapping editor PRs (#994) | Sharp editor in Live 12; #1427 also adds a stage view | owner: pick #1602 or #1427 for the DPI half; Live 12 check (PC) |
| #1607, #1608, #1611 | draft stack on #1607 | LLE: SMP gate job, A:52 cause, MIDI program recall (beans `d83b` part, `a701`, `c3lg`) | merge |
| #1612 | draft | Which "needs hardware" questions the firmware answers | merge (W21 depends on it) |
| #1613 | draft | Organ B3 C2 against its hardware recording | merge (W4 uses it) |
| #1485 | draft | Default flips against the LLE, A:35 and A:36 | merge |
| #1609 | ready | Version 0.1.18 | owner merges and tags |

Opened or merged after this list was checked. They change the packages below:

| PR | Effect on this list |
|---|---|
| #1615, #1616 (open) | Firmware Leslie and `organ/` files. Start W3 and W4 after both are merged or closed |
| #1617 (open) | Ports the Master Clock tap rule. Drop it from W21 |
| #1600, #1602, #1607, #1608, #1609, #1611 (merged) | Their rows above are done; W18, W22 and W24 no longer wait for them |

## 2. Open user bug reports

| Issue | Report | State on `main` | Class |
|---|---|---|---|
| #1237, #1236 | A:36 and A:35 unlike hardware | #1485 compares them; no fix | CLOUD (W14) |
| #940 | A:29 kick missing, A:17 Dual Gates | Research notes exist; still reported | CLOUD (W14) |
| #929 | MOD1 wah, CC11 morph in AU | bean `w929` | CLOUD (W6), reporter's MIDI channel open |
| #994 | Small or blurry GUI | #1602 / #1577 / #1427 | PC |
| #1217 | Notes drop at the voice limit | likely #1599 / #1541 (not verified) | wait, then retest |
| #1204 | Compressor crackle | compare #1588; owner asked for a 0.1.16 retest | reporter |
| #1222, #1157 | Presets not saved in DAW; Piano A locked | owner asked for a 0.1.16 retest | reporter |
| #941 | Other piano libraries | partial SFZ shipped | reporter / OWNER |
| #691, #654 | CPU load | bean `c882` | CLOUD (W23), PC to confirm |

## 3. Items

### 3.1 CLOUD

W1 to W16 can start now. W17 to W25 wait for the PR named in section 5.

| Pkg | Item (bean) | What is missing, and evidence | Effect on sound or use |
|---|---|---|---|
| W1 | Census re-run (`y6wg`, `xic0`, `tg1t`) | No full-sound census on current `main`; `lle-parity-census` dated 2026-12-20 has no synth audio; firmware routing not the census default | Ranks everything else (263 synth, 59+ organ, 155 piano-layer programs) |
| W2 | ARM vs native event diff (`nev1`) | `arm-native-event-diff.md` says `Scope: partial`, 1 program | Cheapest way to find note and gate bugs in the default engine, all 384 |
| W3 | Firmware Leslie (`swb2`, `lspf`) | Generated `fw_leslie_typed_*` / `_main_*` files and `tools/fx_leslie_typed_gen.py` still present; over 0.8 ms per 128 block; drive colour 9.2 to 10.7 dB on 4 programs (organ-census s4) | Blocks firmware Leslie default (B3 24) |
| W4 | Organ accuracy (`lvc1` organ part, #1613 follow-ups, organ-census s2) | Native scanner depth 2.5 to 3x too deep, key click 9 to 16 dB strong, lower drawbar levels; Farfisa +7 to +10 dB; LLE ignores drawbars | B3 and Farfisa programs (B3 24) |
| W5 | Piano resonance and pedal noise (`strr`, `pdnr`) | No `0xC00C06D4` in `crates/nord-core/src`; String Res levels other than 0 dB untested; pedal noise is invented, caller of `0xC00BAAB4` unknown (OQ91) | String Res 223; pedal noise on about 240 programs |
| W6 | Wah (`w929`, leftover of `fsp1`; no bean for the colour gap) | Piano Wah programs differ 10 to 17 dB in colour with matching sources (`lle-mixed-program-piano.md` s7); PED follow of Control Pedal unconfirmed | Wah programs (-), issue #929 |
| W7 | Mod and EQ small items (`ajnu`, `98f3`) | No L/R test that Mod 2 Vibe VARIATION is mono; EQ index formula at `0x1BE108` not derived (OQ21) | Test and provenance; EQ preset rows (-) |
| W8 | Reverb speed (`ycc4`) | Port about 1.3x, goal 2x (`fw-reverb-speed.md`) | CPU on the default reverb (325 programs) |
| W9 | ND Manager (`3l0e`) | No `cbin/sound_folder.rs`; no memory meters or duplicate finder | Library use |
| W10 | OS update robustness (`c6kq` 3, 4) | `dsp_image/test_matrix.rs` covers only v1.66 and v1.68 | Next OS update |
| W11 | SHARC peers and tags (`lla6`, `lla7`, `lla9`, `llab`) | `FxPeer` still in `runner/fx_run.rs`; `STAGING_FILL` in `runner/live_sy.rs`; `runner/msg.rs` timing ASSUMED | LLE fidelity only |
| W12 | ARM machine (`lla3`, `irqd` re-derive) | Device reads unnamed (OQ51); goldens not re-derived with IRQ deferral | LLE only |
| W13 | LLE live engine (`lle5`, then `lle6`, `lla8` resampler) | No real-time safe `process_block` in `crates/nord-lle/src`; 43,402 Hz not resampled; only `FakeBackend` attached; `LleBackend::probe` returns `Unavailable` | Blocks an LLE backend (not the default engine) |
| W14 | Bug research (#1237, #1236, #940) | No per-program cause recorded for the current `main` | User-visible, 4 programs |
| W15 | Synth probes, research only (`om1b`, `dxud`, `af6y`, `vxq7`) | Stage unison P words only verified for saw and SUPER 3; SY key messages; quiet arp programs | 95 programs ignore Unison on stage waves (66 over 10 dB width); 18 peak under -35 dBFS |
| W16 | Oracle measurements (`ffx1`, `7d2q`) | No same-input row for Vintage Strings or TapePiano AT; no tap is host scale; 152-program `--bus-layers` census not run | Measurement quality (122 of 244 non-piano had an FX share over a limit) |
| W17 | Synth gaps after the switch flip (`fsy1`, regressions s3, s4, `causes` s3) | Default oscillator rows up to 12 dB high with filter off; arp and LFO phase not compared; HighPass/BandPass drive 2nd harmonic 16 to 23 dB under; 9 to 18 kHz unattributed | 115 synth-only programs over a limit; drive 80 |
| W18 | Sample playback (`xndm`, sample-pitch-census s11, `9xuk` doc row) | `synth/render.rs` `kernel_for_key(v.note)` ignores Octave Shift; loop audio not compared; no 384 sweep for `--sample-loop-fw` | 119 programs; default zone wrong on about 26 % of voices |
| W19 | Extern layer and MIDI out (`ymci`) | `editor/menu_ui_only.rs` still lists `extern.*`; plugin sets no `MIDI_OUTPUT` | DAW users driving external gear |
| W20 | Modern UI: messages, menus, Live Mode (`0u5u`, `m1dv` 9, 10) | `program_ui.message` read only by tests, so "Piano not found" never shows; "Live Mode is not available" in `modern_ui/mod.rs` | Everyday app use |
| W21 | Ports the firmware answers (#1612) | String release on PNO core 2; 56 voice sample list; MasterClock KB Sync "Soft"; tempo clamps are 30..300 (firmware 25..397 external, dial max 240); Farfisa key stagger; 12 segment LED ladder | Small, several areas |
| W22 | FFS and library (`7ssr`, `wy05`, `veju`, `pyqg`) | SMP mailbox unchecked on v1.68; second SMP region untested; one program in the store | LLE only |
| W23 | Engine CPU (`c882`, TD-14, 4ok5 repaint cap) | Worst case 1.78 / 3.26 ms mean/p99, target 1.6 / 2.6, PRD 0.8 | Crackle under load, all platforms |
| W24 | LLE A:52, unison census, unclocked pad (`z0mb`, `9qat`, `jejc`, `d83b` rest, `gf6r`) | No fast-vs-exact figure on a real program; one stand-in sample per layer; SMP receiver scale ASSUMED | Oracle quality (59 programs with sample layers B/C, 155 with piano) |
| W25 | Docs hygiene and tech debt | See section 6. TD-37 dead input code, TD-38 alloc tests miss FX workers, TD-26, oversized files (`render_opts.rs`, `jit.rs`, `piano.rs`) | Maintainability |

Unpackaged CLOUD items, small or gated: `lle3` / `arm-sb` / `lle2` exactness gates (timing numbers need a quiet host); `lle4` threaded scheduler after #1607, #1611; `lle9` retire `arm_sb_ab.rs`; `sp0r` SPORT wire (OWNER may drop it); `lla4` topology table; `qll9` Vox key flags; `b3sc` stage against oracle samples; `69p5` rotor reverb compare; `ubmo` provenance tags in `fx/mod.rs` (after #1371, #1600); `rh3z` note detection check; `aclk` SPI1 converter read (OQ45); ROADMAP:367 cabinet bank for organ and piano Amps (5 to 7 programs); ROADMAP:396 delay routine null (after #1592); ROADMAP:419 Transkun adapter (needs a GPU); static firmware questions OQ26, OQ63, OQ68, OQ79, OQ81, OQ83.

### 3.2 KEYBOARD

| Recording or action | Beans, questions | Effect |
|---|---|---|
| Organ and piano level at a known fader, analog out | `i0c8`, `lla8`, OQ86, ROADMAP:449 | Absolute level (155 piano programs, all organ) |
| Saw filter sweep at 3 Env Amt values; noise through each filter type | `o000`, `dowg` | Filter law: 190 and 233 programs |
| Filter Drive 0 and 3; Unison 0..3; reverb types 3 and 4 | `96r4`, `om1b`, `dxud`, `vkfv` | about 80, 95, 265 programs |
| Sustain release timing; one arp note against its step | `zyx9`, `hwe8`, OQ32 | CC64 on 288 synth programs |
| 10 s held piano note | `zf7l`, OQ20 | all `.npno` held notes |
| Single-note B3, percussion, key click, scanner V1..C3, second Leslie speed, Vox attack | ROADMAP:328, 340, 524, 565 | organ |
| Cabinet fit clips; FLAM wiring; Clav rocker setting | `4p0s`, OQ92, OQ95 | few programs |
| Restore a manager-written backup; Master Clock KBS and tempo range | `ktpw`, `ndmg`, `m1dv` 11, OQ31, OQ65 | library safety |
| Board measurements: crystals, SPI and peek-port timing, keybed link | `cdes`, `aclk`, `36hw`, `pr1p`, `lla2`, OQ45, OQ52 | LLE timing |

### 3.3 PC

| Task | Beans |
|---|---|
| Plugin loads and looks right in Reaper, Bitwig, Live 12; VST3 checklist; aux outputs 3-4; Logic AUv2 state retest | `hud1`, `pt0l`, `sg94`, `pvb3`, `ux21`, `l669` |
| 2x frame under 4 ms; FX worker and CPU timing on Windows and macOS; RT scheduling; PGO and LLE gates on an 8+ core host | `4ok5`, `c882`, `rtsc`, `tqci`, `pg0r`, `lle9`, ROADMAP:202 |
| Re-run the clip guard (D22) with the local video clips: filter gap, P rows, A:18 kick, A:25, piano two-clip level, B3/Vox presence | `fcg1`, `85lr`, `shrk`, ROADMAP:141, 305, 365 |
| FX against the demo video; Vox A:84 ablation; hardware comparison scoring | `t5zr`, `3o4j`, `axzd` |
| Kontakt files: group membership, envelopes, IR refs, rate mapping | `ckiq`, `zgmb`, `yw1c` |
| Ubuntu 22.04 bare-host AppImage run | `nyqj` |

### 3.4 OWNER

| Decision | Note |
|---|---|
| Merge or close the PRs in section 1; tag 0.1.18 | largest step |
| Default flips with evidence and no PR: firmware cutoff (fails a 17 clip guard, D1296), sample pitch and loop (119), B3 processor, scanner and Leslie (colour 8 to 3 dB on 18 programs; CPU), reverb SHARC bounds (D1243, 325), sustain hold and re-strike, piano release family, WAVE bank (D127), mouse velocity (D084), flip policy D136 | D22 |
| Remaining class C firmware tables (30 baseline paths: B 1, C 27, D 2); migration changes the sound without the OS file (`u8o2`), then history rewrite (`eh57`) | legal |
| LLE as opt-in or default engine (`lle7`, D2/D119); IRQ deferral default (`irqd`, D1549); tick budget (`lla1`, D268); Phase 8 gate 1a (not met) | |
| Branch protection and repo description (`6fbu`); purge old PR refs (`vt4r`); trademark (`0s8y`); counsel (`4qmh`, `ns2j`); updater signing key (TD-36) | account actions |
| Close or scrap: `5m4r` (velocity layers, 0 factory programs), `pk7d` (only the hardware box), `qn8j` (one superseded box), `trkb` (all own boxes ticked, epic parent), `lle2` (gate duplicated in `arm-sb`), `6c08` LED scope, `3n0d` photo counts, retire `85lr` flags | bean triage |
| Bulk-accept proposed decisions: 264 files say `proposed`. By a flag-name heuristic (not reviewed one by one) about 36 name only default switches, about 110 name an opt-in or tool flag (only the default flip is open), about 118 name no flag | doc pass after approval |
| Smaller product choices: default SFZ (OQ1), web demo host (OQ5), `.npdl` pedal files (`pdnr`) | |

## 4. Work packages that can start now

Paste the common preamble and one brief into a new session. The owned paths of W1 to W16 do not overlap each other or the source files of the PRs open when the list was checked (section 1 lists later ones: W3 and W4 overlap #1615 and #1616). Exceptions are named in the row. Docs edits (specs, ROADMAP) can still conflict and are merged by hand.

### Common preamble

```text
Repo ymatrix1/nd-matrix-1. Read AGENTS.md and .agents/rules. Start from current origin/main on your own branch.
First run: gh api 'repos/ymatrix1/nd-matrix-1/pulls?state=open' and do not repeat work an open PR covers.
Read docs/research/remaining-work-2026-12-26.md for your package, then verify each item against the code before working on it.
Edit only your owned paths plus your own beans, specs and research notes. If you need another file, say so in the PR and keep that edit minimal.
New or changed code ships tests. Tag constants VERIFIED / EMPIRICAL / ASSUMED. Do not change a default that changes sound: add an opt-in and list it for the owner.
OS update and factory bank: see "Local reference data" in AGENTS.md. Never commit firmware bytes, disassembly or samples.
Run every check in "Checks before pushing". Commit with git commit -s. Open a DRAFT PR using the PR template. No em dashes.
```

| Pkg | Owned paths | Brief |
|---|---|---|
| W1 | `tools/lle_full_census.py`, `lle_parity_census.py`, `lle_program_census.py` and tests; `docs/research/lle-parity-census.md`; a new census note and data | Re-run the full-sound census on current main with `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`, including the synth_smooth, synth_dance and boxxx lanes (beans y6wg, xic0). Publish a new ranking per program, filter type and oscillator family. Do not fix engine gaps. |
| W2 | `tools/arm_native_event_diff.py` and test; `docs/research/arm-native-event-diff.md`; `data/*events*`, `data/arm-native-event-diff.csv` | Bean nev1: regenerate the diff over all 384 programs (`native_event_trace`, then the tool with `docs/research/data/arm-dsp-events.json`). Rank native note, gate and velocity mismatches and file the top causes as beans. |
| W3 | `crates/nord-core/src/fx/fw_leslie*`, `fx/tests_fw_leslie*`, `tools/fx_leslie_typed_gen.py` | After #1615 and #1616. Beans swb2, lspf: replace the generated Leslie sections with hand written equations, bit identical, section by section, with before and after timing against 0.8 ms per 128 block. Then measure drive-stage input level native against LLE on B3 Shade (organ-census s4); if the fix is outside fx/, report it. |
| W4 | `crates/nord-core/src/organ/`, `level_chain.rs`; organ notes | After #1615 and #1616. Read PR #1613 and organ-census-2026-12-26 s2. Verify scanner depth, key click level and lower drawbar levels against the LLE and ARM, fix behind opt-ins, then look at the Farfisa residual (bean lvc1). Run organ goldens. |
| W5 | `crates/nord-core/src/piano/resonance_voices/`, `piano/pedal_noise/` | Beans strr, pdnr: port Piano String Res Level (`0xC00C06D4`) for levels other than 0 dB with a test against ARM words; find the caller of `0xC00BAAB4` (OQ91) by static analysis. Avoid `piano.rs` (PRs #1444, #1591). |
| W6 | `crates/nord-core/src/fx/fw_wah.rs`, `fw_awah.rs`, `fw_mod1*.rs` | Ablate the Wah path on Classic Wah Clav against the `--piano-post-stage` oracle and explain the 10 to 17 dB colour gap. Then the cloud part of bean w929 and issue #929 (PED follows Control Pedal, CC11 morph in AU: report if it is in the plugin). |
| W7 | `crates/nord-core/src/fx/modulation.rs`, `fx/fw_vibe_stage.rs`; `98f3` notes | Bean ajnu: add the L/R test that Mod 2 Vibe VARIATION is mono in both implementations, fix if it fails, close the bean. Then bean 98f3: derive the EQ index formula from the constants at `0xC01BE108`. |
| W8 | `crates/nord-core/src/fx/fw_reverb.rs`, `fw_rv*.rs` | Bean ycc4: profile the reverb port and make it faster, bit identical on the reverb goldens. Do not change release or LTO profiles. |
| W9 | `crates/nord-manager/`, new `crates/nord-core/src/cbin/sound_*.rs` | Bean 3l0e: sound folder view, memory meters, duplicate finder, with synthetic fixtures. Leave memory units and pack banks ASSUMED. |
| W10 | new `tools/ns4_update_matrix.py` and test; `docs/RELEASING.md`; `docs/research/arm-layout-discovery.md` | Bean c6kq criteria 3, 4: run the layout finder and `ns4 inspect` over every update from v1.44 to the newest and tabulate; add the release-time step. |
| W11 | `crates/nord-sharc/src/runner/{fx_run,live_sy,msg,audio_bus_sy}.rs`, `core/sdram.rs`, `core/periph/`; `crates/nord-lle/tests/assumption_cross_checks.rs` | Beans llab, lla9, lla7, lla6, in that order. Replace stand-ins with firmware data or retag with a named check. |
| W12 | `crates/nord-arm/src/machine/{sysbus,poll,regs,irq}.rs`, `cpu/`, `mem.rs` | Beans lla3 and irqd: name the remaining device reads and re-derive goldens with IRQ deferral. Do not flip the default (D1549). |
| W13 | `crates/nord-lle/src/` (`engine.rs`, new `resample.rs`), `crates/nord-plugin/src/lle_bridge/` | Bean lle5 then lle6: real-time safe `process_block`, resampler to host rate, live backend. Overlaps #1595 and #1588 only in `nord-plugin/tests/lle_bridge.rs`. |
| W14 | new research notes only | Issues #1237, #1236, #940: render A:35, A:36, A:29, A:17 native and LLE on current main, name a cause per difference, file beans. No engine edits. |
| W15 | new research notes, `tools/` probe scripts | Beans om1b, dxud (unison P words with an ORG core 2 probe, `kOscUnison` 0..3), af6y (SY key messages), vxq7 (re-measure quiet arp programs with a longer hold first). No engine edits. |
| W16 | `tools/lle_fx_same_input.py`, `program_rank_chain.py`, `smp_bus_levels.py`, `census_level_law.py` and tests | Beans ffx1 and 7d2q. Coordinate run settings with W1. |

## 5. Work packages that wait for a PR

Use the same preamble. "Paths" are what the session will edit.

| Pkg | Start after | Paths | Brief |
|---|---|---|---|
| W17 | #1595, #1599, W1, W16 | `crates/nord-core/src/synth/` except `sample_*` | Bean fsy1: re-rank synth-only programs, then fix in order: oscillator level rows with filter off, arp and LFO phase at note-on, HighPass/BandPass drive harmonic. |
| W18 | #1600 (and after W17 if both need `render.rs`) | `synth/sample_*.rs`, `synth/render.rs`, `sinc/` | Bean xndm: apply Octave Shift to the kernel key under `--sample-pitch fw`; work the sample-pitch-census s11 list; 384 sweep for `--sample-loop-fw`. |
| W19 | #1371 merged or closed | `crates/nord-plugin/src/{lib,midi}.rs`, new `params_extern.rs`, `editor/menu_ui_only.rs` | Bean ymci: Extern host params (new ids only) and MIDI output with no allocation in `process()`. |
| W20 | #1427 merged or closed | `crates/nord-gui/src/modern_ui/`, `panel/bay_program/` | Show `program_ui.message` in the UI (bean 0u5u), then Cancel revert, Store audition and Live Mode (bean m1dv 9, 10). |
| W21 | #1612, #1591, #1599, W4 | `midi_clock.rs`, `engine/{clock_sync,pedal_assign}.rs`, `fx/{types,delay}.rs`, organ Farfisa stage | Port the rows #1612 marks as answered; each "once" row gets a committed check. |
| W22 | #1611 | `crates/nord-lle/src/{ffs_image,program_store}.rs`, `nord-arm` `flash_service.rs` | Beans 7ssr, wy05, veju, pyqg. Do not run with W13 if `engine.rs` is needed. |
| W23 | all sound PRs, alone | engine, `fx/`, `synth/`, `organ/` | Bean c882: bit-identical optimisation of the worst case; list bit-changing options for the owner. |
| W24 | #1607, #1608 | `crates/nord-tools/src/bin/lle_engine_run/`, `crates/nord-lle` bind | Beans z0mb, 9qat, jejc, d83b, gf6r. |
| W25 | section 1 mostly merged | `docs/`, dead code in `nord-gui/src/panel/ui_state` | Fix section 6, regenerate the feature gap census (`tools/program_gaps.py`), TD-37, TD-38, TD-26, then file splits. |

## 6. Stale notes found

All rows below were fixed on 2026-12-26 (W25).

| Where | Stale claim | Fact |
|---|---|---|
| TECH_DEBT TD-02 | no MIDI port picker | Settings has a MIDI input card (`modern_ui/overlays/settings.rs`) |
| TECH_DEBT TD-17 | program transpose not applied | applied by default (`--legacy-program-transpose` opts out) |
| audio-remaining rows 2, 3, 5, s2 | listed PRs are drafts or faults open | #1452, #1466, #1467, #1486, #1496, #1556, #1566 merged; beans `r0ck`, `4w9l`, `h7he`, `87q2` completed |
| synth-fast-engine-audit G03, G19, G31 | switches off, Mod 2 open | on by default (D1314, D1467); edit after #1599 |
| feature-gap-census | dated 2026-12-24 | predates #1486, #1525, #1598 |

## 7. Bean cleanup in this change

| Bean | Action |
|---|---|
| `ns4-fsp1`, `ns4-orcl` | all criteria proven in code; completed and archived with a summary |
| `ns4-fwcc`, `ns4-wprl` | already completed; moved to `.beans/archive/` |

122 beans stay open (109 in progress, 13 to do). No other bean had every criterion proven.

## Implications

- The project is not a few fixes from done. The default-engine gains are mostly ported and wait on review, flips and measurements.
- A large share of open beans are LLE research. They do not change what a player hears, because the LLE is not a selectable backend. The owner can park them to finish sooner.

## Follow-ups

1. Run W1, then re-order W3 to W7 and W17 by its ranking.
2. Update this list, or replace it, when section 1 has merged.
