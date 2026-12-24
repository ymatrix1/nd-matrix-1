### D1314a. Every switch verified against the firmware is on by default

- **Status:** accepted 2026-12-22 (written for pull request 1284, which pull request 1314 replaces; numbered here).
- **Decided by:** repo owner ("feel free to flip everything that is validated through firmware and lle"), relayed by the coordinating session; the owner reviews the numbers before merge.
- **Context:** D1152 and D1158 kept validated switches opt-in when they moved the D22 guard score the wrong way. The owner lifted that rule for behaviour verified against the firmware and the LLE.
- **Decision:** a switch is on by default when its behaviour is verified against the firmware (ARM; SHARC LLE or oracle where the DSP can see it) and turning it on adds no new `ASSUMED` or unmeasured part that shapes the sound. Assumptions the old default already carried do not count. (The clean drive is already the default by D1208, program Transpose and the CC7 volume law by D1169.) Every flip has an opt-out, and `--legacy-all` covers all.

| Switch | Evidence | Opt-out |
|---|---|---|
| Ping-pong send matrix, digital delay only | D486 | `--legacy-delay-ping-pong` |
| PUMP clock word | D316, D353, D366 | `--legacy-pump-clock-law` |
| Delay swing divisions | D1084 (ARM) | `--legacy-delay-swing` |
| Amp EQ and compressor at the DSP frame rate | D1140 | `--legacy-eq-comp-rate` |
| Mod 1 rate Morph | D1155 (ARM) | `--legacy-mod1-rate-morph` |
| B3 percussion dry gain 0.7 | D289; the live LLE run never delivered the enable word | `--b3-percussion-gain off` (with `--b3-percussion-envelope off`: the envelope implies the gain) |
| B3 percussion envelope and levels | D465 | `--b3-percussion-envelope off` |
| Vox vibrato from the Vox type | D1089 | `--vox-vibrato-program off` |
| Unison loudness of one voice | D1151 | `--legacy-synth-unison-weights` |
| Settled envelope rate tables | D212, D237 | `--legacy-synth-settled-rates` |
| Cutoff knob words | D490 | `--legacy-synth-knob-words` |
| Arpeggiator RANGE law | D1083, D1125 (captured from the ARM, OQ71 answered; only where a panel edit's thirds land is `ASSUMED`, in place of the old 4 semitones per third) | `--legacy-synth-arp-range-law` |
| Amp EQ words from the ARM's laws | D1179a (full ARM capture; the old tables' product form was `ASSUMED`, up to 12.5 dB off) | `--legacy-eq-word-laws` |
| Spring reverb colour words | D1165 (captured words, equal to the oracle word for word) | `--legacy-spring-color` |
| B3 percussion key weights, with a readable OS update file | D1175, D1189 (table verified; within 0.64 dB of the bit exact stage) | `--b3-percussion-weights off` |

- **Not flipped:**

| Switch | Reason |
|---|---|
| Ping-pong on an Analog delay | where the drive sits in the crossed loop is `ASSUMED` (opt-in `--fx-delay-ping-pong`) |
| `--chorus-ext40` | does not fit real time: 19.50 CPU-s for 120 s of one layer against 3.36 for the f32 port (measured for D1152), about 0.43 ms of a 128-frame block per CHOR layer, so seven need about 3.0 ms of a 2.67 ms deadline (PRD budget 0.8 ms). The outputs differ by a -81 dB residual |
| `--fx-delay-fb-rate` (D1219), `--fx-mod-call-rate` (D1215) | landed while this was measured; their guard numbers come in a separate pull request |
| `--fx-delay-fb-chorus` (D1223), `--fx-delay-fb-space` (D1227), `--synth-arp-accent-law` (D1228), and `--fx-delay-fb-vibe`, `--fx-delay-fb-flam`, `--fx-delay-fb-ens`, `--fx-reverb-sharc-bounds`, `--fx-reverb-ring-words` (flip approved by the owner, for a later batch), `--synth-filter-drive`, `--synth-mono-return-law`, `--fx-synth-cab`, `--synth-glide-law`, `--synth-lfo-unipolar`, `--piano-stream-edges` | landed while this was prepared; not measured here |
| `--fx-delay-line` (D1173) | engine sample scale as the FX bus scale, and the call shape for synth units, `ASSUMED` |
| FM Unison | placeholder voice |
| Piano chain, slew, ring | rejected by ear (owner) |
| `--synth-fw-adr-law` | not verified against the oracle (PR 1153) |
| `--sample-pitch fw` | root and sample rate fields tagged `ASSUMED`, interrupt wiring `EMPIRICAL` |
| `--leslie firmware`, `--leslie-drive` | level stage open, ring pointers `EMPIRICAL` |
| Organ key click off | firmware and LLE cover only the organ chip; the hardware high band source is not located (D345) |
| Octave limit | split keyboards unmeasured (D1116) |
| Amp EQ 4-frame synth routine (`--eq-unit-calls`, D1179) | the synth unit's own words are not wired |
| A-Pan and Tremolo follow the Master Clock (`--fx-mod1-clock`, D1170) | where the free-running clock word starts is `ASSUMED` (the words and `N(v)` themselves are captured and match the LLE) |
| Analog delay mode (`--fx-delay-analog`, D1177) | FX bus scale `ASSUMED` |
| Compressor response, compressor first, Mod 1 unit calls | bit to word mapping, position and pass structure `ASSUMED` |
| To Rotary without drive | no firmware or LLE word |
| Vox key queue; Farfisa, B3 Bass and B3 processors | drain phase, flags, jitter and fitted factors `ASSUMED` |
| Rotary cabinet and rotary drive laws | `EMPIRICAL` constants |
| Piano timbre, dyn comp, key-up, unison, type gating, bus scale | keys, flags, mappings or receiver scale `ASSUMED`, or manual only |
| Master stage and compressor | rate mapping and position `ASSUMED` |
| Swell and bend laws | B3 bleed, CC4 and other ranges `ASSUMED` |
| Filter gain, filter law, stage 3, FM, noise row oracle, envelope law (`fw-env-law`), fixed osc ctrl, sustain pedal | fitted, `ASSUMED` or not run |

- **Why:** the owner prefers the firmware behaviour over the guard score once it is verified.
- **Alternatives:** keep the D22 score as a gate (rejected by the owner); put analog ping-pong in the default too (rejected: its drive placement is not verified).
- **Impact:** default renders change. D22 guard, 17 clips, lower is better: 3.481 with all 15 off, 3.566 on (+0.085, 11 wavs differ); the settled rate tables alone are +0.082, for the reason in [synth-env-pass-period](../research/synth-env-pass-period.md) section 9. The EQ frame rate adds about 0.8 ms of latency to every layer. A panel RANGE of two octaves now walks two octaves (a single key plays two notes, not three); the program's stored RANGE still plays as stored. The golden renders are re-recorded (Windows x86_64 release): `engine`, `synth`, `organ` and `fx` move, `piano` is byte identical; before this change the same machine reproduced the recorded `engine`, `synth`, `organ` and `piano` hashes. The GUI's Organ and Synth preset buttons copy the switches they now have to restore. Amended by D1314: the "Firmware" preset now turns the file-backed organ tables on; "Classic" leaves them unset, which `apply_exact` (the GUI path) reads as off. The synth chains' compressor stays at the host rate under `eq_comp_rate`, the ping-pong matrix on organ units needs the explicit opt-in, and the plugin preloads the organ tables. The `parity_variants` of the flipped switches change nothing any more. The standalone also reads the percussion key weights while it builds an engine (`preload_default_organ_tables`, D1158), not on the audio thread. The switches waiting for the 17 clips, with the local commands, are listed in [flips-to-validate](../research/flips-to-validate.md).
