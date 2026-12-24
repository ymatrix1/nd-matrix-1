### D1314. Ported switches with a firmware check are on by default

- **Status:** accepted 2026-12-24 (pull request 1314 merged)
- **Decided by:** the repo owner (2026-12-22: "pode ligar por padrao o que ja esta portado", limited by an earlier rule of the same owner to what is validated against the firmware or the LLE). The list below is the implementing agent's and the owner reviews it with the pull request.
- **Context:** several ports were opt-in only because no owner approval existed when they were written. Others are opt-in because evidence is missing. The third batch ([D1314a](D1314a-every-verified-switch-is-the-default.md), 15 switches) is carried by the same pull request, which replaces pull request 1284; this record covers the switches added on top of it and the fixes from its review.
- **Decision:** the nine switches below are on by default. Each has its own opt-out and `--legacy-all` covers all of them (`render_opts_ported.rs`).

| Switch | Opt-out | Firmware check | Still ASSUMED or open |
|---|---|---|---|
| Mod 1 / Mod 2 call rate (D1215) | `--legacy-mod-call-rate` | oracle | no hardware recording |
| Delay feedback filter rate | `--legacy-delay-fb-rate` | words and unit rates | |
| Synth Amp EQ routine (D1179) | `--legacy-eq-unit-calls` | install rows and oracle | piano unit words, as in the old default |
| Synth glide law | `--legacy-glide-law` | ARM and DSP run | only Analog layer A probed |
| Arp accent law | `--legacy-arp-accent-law` | run | the first note after a key press |
| Fixed Osc Ctrl on WAVE / PURE pulses | `--legacy-fixed-osc-ctrl` | stage listings, manual p.31 | no second writer of the word was searched |
| Vox key queue (D1104) | `--legacy-vox-key-queue` | ARM, 127 of 127 | drain phase of the queue, as in the old default |
| Synth sustain pedal (SUSTPED) | `--legacy-synth-sustain-pedal` | program bit and ARM hold logic | see below |
| Compressor Fast words (D362) | `--legacy-compressor-response` | words and bit polarity, oracle null -110 to -120 dB ([D1288](D1288-compressor-position-is-after-the-amp-fast-words-verified.md): ready for default) | changes the programs that set Fast (14 factory programs) |

Four of these were left off by D1314a. Its own rule decides here: a flip must add no new `ASSUMED` part that shapes the sound, and assumptions the old default already carried do not count.

| Switch | D1314a reason | Why it is on here |
|---|---|---|
| `eq_unit_calls` | the synth unit's own words are not wired | the old default used the same piano words, on the wrong routine. Computed from the words, the worst error against the synth unit goes from 17.8 dB to 0.9 dB with bass and mid fully cut ([fx-eq-words](../research/fx-eq-words.md) s8); no synth unit oracle run |
| `vox_key_queue` | drain phase `ASSUMED` | the old default used the same drain phase; the order and ticks are what changes, and they match the ARM in 127 of 127 cases |
| `synth_fixed_osc_ctrl` | listed with the fitted or not run switches | the two stage listings never read the word, the pulse width word is a run result and the manual says Osc Ctrl does not affect these waves ([synth-osc-ctrl-fixed](../research/synth-osc-ctrl-fixed.md)). A wavetable therefore also ignores the oscillator envelope and LFO on Osc Ctrl |
| `synth_sustain_pedal` | listed with the fitted or not run switches | see below |

**Reverb pointer words.** This branch also flipped them. The same flip then landed on `main` on its own ([D1330](D1330-reverb-ring-words-on-by-default.md), pull request 1330), so it is no longer part of this decision. The LLE note numbers of pull request 1000 (T60 1.2 s) were measured with the captured words, and their test selects those.

**Sustain pedal.** A program's own SUSTPED bits are decoded (firmware default on, D97), and the app and the plugin already hold synth layers on CC64 (D97a); only the engine and the offline renders did not. The ARM hold logic has been run ([synth-sustped](../research/synth-sustped.md) s5). Against it: the research asks for a second pedal clip before promoting, which was not measured, and the one clip measured with the pedal got a worse spectral score (1.42 to 1.68, with tail, hold and release closer, D97). The cause of that score is not root-caused (the held pad piles up below 130 Hz) and no constant was tuned. The half pedal (the firmware holds from CC64 = 64 and releases only at 0) and sostenuto stay opt-in (pull request 1277); a program load keeps the notes they hold.

**Fixes from the review of pull request 1284.**

| Finding | Fix |
|---|---|
| With `eq_comp_rate` on, the synth chains' compressor moved to the DSP frame rate, although their unit runs at twice that rate and its cadence is not measured | the compressor of a synth chain stays at the host rate |
| Layer Init could undo an opt-out | fixed on `main` (pull requests 1282 and 1264); this pull request adds filter drive, Mono return and Osc Ctrl envelope velocity to the kept switches |
| Organ units ran the digital ping-pong matrix, which was checked for the delay of the other units | on organ units it needs `--fx-delay-ping-pong` |
| The plugin read the file backed organ tables on the audio thread | preloaded when the engine is built |
| The "Firmware" preset turned the organ tables off | it turns them on |

Left off:


| Switch | Reason |
|---|---|
| `synth_fw_env_law`, `fw_adr_law` | regression on hardware clips (D327, D223). Only the Ladder24 form of the env law (`synth_fw_env_law_ladder`) is on by default, by D1302 |
| `delay_line` | bus scale ASSUMED; repeats up to +7.6 dB |
| `delay_analog_fw` | bus scale ASSUMED; time glide ASSUMED outside the organ unit |
| `delay_fb_chorus`, `delay_fb_space` | colour the dry note, against the manual; no hardware recording; `space` adds one clipping program |
| `piano_key_up` | unit mapping ASSUMED |
| `piano_unison` | pan law and channel order not measured |
| `piano_dyn_comp` | evidence is absence in the LLE only (D450, D1226) |
| `piano_timbre_gain` | class family map EMPIRICAL |
| `synth_stage3` | cutoff unit ASSUMED; worse on its only clip |
| `compressor_first` | not firmware behaviour: the ARM links the compressor after the amp / EQ (D1288) |
| `mod1_clock` (A-PAN / TREM under Master Clock, D1170) | where the clock word starts is ASSUMED (the same reason as in the third batch, pull request 1284) |
| `sample_pitch_fw` | regression in the D1158 batch; root and sample rate fields ASSUMED |
| `synth_fm_unison`, `synth_fw_fm` | built on a placeholder FM voice; level and depth not validated |
| `chorus_ext40` | CPU: about six times the f32 port for a difference below -80 dB (D1152) |
| `synth_octave_limit` | split keyboard not measured |
| `mod1_unit_calls` | pass structure ASSUMED |
| `lfo_unipolar`, `piano_stream_edges`, `synth_cab`, delay `vibe`, `flam` and `ens`, `stage_unison`, `filter_drive`, `mono_return_law`, `osc_ctrl_env_velocity`, pedal hold and re-strike (1277), `synth_fw_osc_ctrl` (D1273), `b3_scanner` (D1261), `mod2_variation_words`, `synth_fw_lfo_gen`, `synth_fw_shape`, `synth_fw_cutoff`, `synth_vibrato_law`, `mod2_fw_rate`, `mod2_unit_words`, `synth_pure_waves` (D1304), `program_fx_global`, `program_performance`, `synth_arp_step_law` (D1297), `compressor_limiter`, the firmware Leslie on the `TO ROTARY` bus | merged or opened while this was prepared; reviewed in [D1314b](D1314b-the-remaining-verified-ports-are-the-default.md), which turns some of them on |
| `to_rotary_no_drive` | hardware behaviour ASSUMED |
| `piano_slew` and the piano chain | the owner listened on 2026-11-15 and preferred the default. The owner may reconsider. |
| SHARC+ reverb bounds (`--fx-reverb-sharc-bounds`) | on hold at the owner's request (relayed 2026-12-23) while the reverb capture is investigated: the captured multi-tap words may be missing inputs, so which tail is right is open |

- **Why:** each switched port does what the firmware does, up to the open parts named, and the owner asked for validated behaviour to be the default.
- **Alternatives:** flip everything ported (rejected: the owner's limit to validated behaviour); flip nothing until hardware clips exist (rejected: the owner has no keyboard, and these ports were checked against the firmware); leave the sustain pedal for later (the owner can still choose this: it is one opt-out).
- **Impact:** default renders change, mostly through the D1314a batch (the reverb words are on `main` since D1330). The switches waiting for the 17 clips, with the local commands, are listed in [flips-to-validate](../research/flips-to-validate.md).
  - D22 guard, 17 clips of `synth_validate.py`, lower is better, run on the owner's computer at `c02ee46c` against `main` at `d2f7db6d`: 3.5006 to 3.5712 (+0.071, worse); `--legacy-all` 3.9359. The largest move is `sweep_12db` 1.65 to 2.61, the settled rate tables ([synth-env-pass-period](../research/synth-env-pass-period.md) s9). That run included the reverb words, which `main` did not have then; this set on today's `main`, and later merges, are not measured. The same run on separate branches: D1314a batch alone 3.481 to 3.566, reverb words alone 3.481 to 3.472.
  - That run also reported 4 clips differing with 19 opt-outs passed. The list lacked `--legacy-synth-unison-weights`. With it, `lead_crunch`, `phat_3osc` and `leaky_stabs` render byte identical to `main` (checked on the programs with generated notes, not the clip events). `ag_zap_saw` comes from `ag_synth`, which takes no `--legacy-*` flag; with the same keys it renders byte identical at `d2f7db6d` and `c02ee46c`, so its score difference comes from the keys passed to that run.
  - Two factory programs start to clip (`Bank F/Synth Clarinet`, `Bank F/Unclocked Pad`). Both are already at full scale ahead of the clamp on `main`, and the simulated firmware does not saturate. Clarinet is mostly the delay ping-pong, Pad the reverb words (D1330, now on `main`) ([flip-clipping-two-programs](../research/flip-clipping-two-programs.md)). No constant was tuned.
  - The plugin has no saved per-project opt-out for any of these switches, and it now reads the B3 percussion key weights when an OS update file is configured.
  - Specs: [effects-and-routing](../specs/effects-and-routing.md), [synth-engine](../specs/synth-engine.md), [organ-engine](../specs/organ-engine.md), [midi-and-control](../specs/midi-and-control.md).

To restore the render from before both batches, pass all of these (`--legacy-all` goes further and also drops older defaults). With them all 384 factory programs rendered byte identical to `main` at `7af96f01` (that list also passed `--legacy-reverb-ring-words`, which `main` did not have on then) (`optin_sweep`, which holds no pedal):

```
--legacy-arp-accent-law --legacy-compressor-response --legacy-delay-fb-rate --legacy-delay-ping-pong
--legacy-delay-swing --legacy-eq-comp-rate --legacy-eq-unit-calls --legacy-eq-word-laws
--legacy-fixed-osc-ctrl --legacy-glide-law --legacy-mod-call-rate --legacy-mod1-rate-morph
--legacy-pump-clock-law --legacy-spring-color --legacy-synth-arp-range-law
--legacy-synth-knob-words --legacy-synth-settled-rates --legacy-synth-sustain-pedal
--legacy-synth-unison-weights --legacy-vox-key-queue
--b3-percussion-gain off --b3-percussion-envelope off --b3-percussion-weights off --vox-vibrato-program off
```
