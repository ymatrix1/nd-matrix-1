### D1314b. The remaining ports with a firmware check are on by default

- **Status:** proposed 2026-12-23 (decided when pull request 1314 is merged)
- **Decided by:** repo owner ("podemos ja ligar o q esta portado por mim"), relayed by the coordinating session, after being told that the 17-clip guard of pull request 1314 gets worse (3.5006 to 3.5712). The owner reviews the numbers below before the merge.
- **Context:** D1314 and D1314a left out the switches that were opened or merged while they were prepared. They were audited one by one against their code, decision records and research notes.
- **Decision:** the rule of D1314a: on by default when the behaviour is verified against the firmware (ARM, SHARC oracle or LLE) and turning it on adds no new `ASSUMED` or `EMPIRICAL` part that shapes the sound. Every flip has a `--legacy-*` opt-out covered by `--legacy-all`; the old opt-in spellings stay accepted.

| Switch | Evidence | Opt-out | Still ASSUMED or open |
|---|---|---|---|
| Organ Octave Shift limit by key zone | D1329, ARM `0xC01B0F6C` (`tools/arm_octave_limit.py`), LLE on the affected program | `--legacy-organ-octave-limit` | moving a split under held keys was not compared |
| Piano Octave Shift limit by key zone | D1341, the same routine, class 1 | `--legacy-piano-octave-limit` | as above |
| `Pipe2` wave, with a readable OS update file | D1327 (LLE within 0.2 dB) | `--legacy-pipe2-wave` or `--pipe2-wave off` | |
| `.npno` stream edge taps and the start position of -4 | D1247, D1331 (bit exact voice model, ARM and sample chip) | `--legacy-piano-stream-edges` | |
| Firmware Osc Ctrl law | D1273 (oracle, worst error 7.8e-6) | `--legacy-synth-fw-osc-ctrl`; `--legacy-fixed-osc-ctrl` (D1314) turns it off too, because the law implies the fixed waves | zero second offsets, which the old mapping did not have either; FM plays on the placeholder voice |
| Osc Env velocity on Osc Ctrl | ARM, `tools/synth_velocity_apply.py depth`, 7 of 7 key bytes | `--legacy-synth-osc-ctrl-env-velocity` | replaces a linear velocity that was ASSUMED |
| Mono priority Off returns by press order | D1283, ARM | `--legacy-synth-mono-return-law` | |
| Sample tail filter | D1317 (ARM selector 194 of 194, SY recurrence; median LLE dry gap 2.30 to 1.75 dB) | `--legacy-sample-deemphasis` | D1317 asked for the clip guard first; the owner's approval above replaces that wait. In the [native against LLE sweep](../research/native-vs-lle-sweep-2026-12-23.md) plain sample programs gain (colour 5.2 to 3.1 dB, 8 better, 6 worse) and the programs that oracle cannot judge read worse (3 better, 41 worse); the 17 guard clips hold no sample layer |
| Compressor second detector at the image's 0.0 | D1266 (oracle null -98 to -108 dB) | `--legacy-compressor-limiter` | no other writer of the word is known; compressed programs get louder |
| Flanger and Vibe variation words | D1267 (ARM words, oracle null) | `--legacy-mod2-variation-words` | the port clears the direct section's state on entering type 7 |
| Mod 1 follows the Master Clock | D1170 (ARM; oracle vectors) | `--legacy-mod1-clock` | D1314 and D1314a left it off because the start of the clock word was ASSUMED. That is the fallback without the PUMP clock law; with the law, on since D1314a, these stages read its never reset word |

- **Not flipped:**

| Switch | Reason |
|---|---|
| `--synth-fw-cutoff`, `--synth-stage3` | stage 3's cutoff unit is ASSUMED and the pair does not resolve it; the firmware cutoff path makes the guard clips worse (+0.691). The [native against LLE sweep](../research/native-vs-lle-sweep-2026-12-23.md) scores both as gains (`stage3` 26 better, 5 worse), so they are candidates once the unit is resolved and the clips run |
| `--synth-stage-unison` (D1334, D1340), `--synth-fw-shape` | the Unison branch for other stage types is ASSUMED, lane routing untraced, one program stays 17 dB too wide |
| `--synth-lfo-unipolar` | the research asks for the Dual Gates and filter bank clips to be scored first; they are only on the owner's machine, and the current law was chosen on them |
| `--firmware-velocity-curves` (D1307) | piano and synth are approximate (up to 15 steps) and two layer channels are EMPIRICAL |
| `--synth-arp-step-law`, `--synth-vibrato-law`, `--synth-octave-limit` | released step counting ASSUMED; 5 to 7 % unexplained against video; synth zone class ASSUMED |
| `--sample-pitch fw` | measured regression (D1158), not measured again since D1325 |
| Pedal hold and re-strike (D1277) | EMPIRICAL for organ layers; 16 voices a layer steal sooner |
| `b3_scanner`, B3, B3 Bass and Farfisa processors | ASSUMED mute, clock and ring-down; over the CPU budget |
| Firmware Leslie, rotary cabinet | level, ring and CPU open; EMPIRICAL fit |
| Piano Dyn Comp, its law, Soft Release, key-up, unison, timbre gain, type gating, string resonance, bus scale | law, base, mapping or family ASSUMED or EMPIRICAL, or incomplete |
| `piano_slew` and the piano chain (with `--firmware-piano-fx1`, D1367) | the owner listened on 2026-11-15 and preferred the default |
| `--fx-reverb-sharc-bounds` | on hold at the owner's request |
| `--fx-synth-cab`, `--fx-delay-line`, `--fx-delay-analog-fw`, delay feedback `vibe`, `flam`, `ens`, `chorus` and `space`, `--fx-mod1-unit-calls`, `--fx-mod2-fw-rate`, `--fx-mod2-unit-words`, `--fx-to-rotary-no-drive` | bus scale, dry-note processing, ring or behaviour ASSUMED, or CPU not measured |
| `--synth-fw-fm` (D1259, D1313a) | the panel's FM wave selector writes only `fm_ratio`, which the firmware voice does not read, so the control would stop working on a loaded FM program (read from the code, not run); note-on operator phases not ported and moving programs still differ ([fm-wave-lle-compare](../research/fm-wave-lle-compare.md) s4); CPU not measured. Against the LLE it is better than the placeholder, so it is the next candidate once the selector is wired |
| `--synth-fm-unison` | placeholder FM voice |
| `--fx-delay-time-fade` (D1342) | what a second time change does during a fade is ASSUMED ([fx-delay-pru](../research/fx-delay-pru.md)); it only acts while the time is turned |
| `--synth-fw-env-law`, `--synth-fw-adr-law`, `--synth-filter-drive`, `--synth-filter-gain`, `--synth-fw-lfo-gen` | guard regressions, EMPIRICAL fit or ASSUMED rates |
| `--program-fx-global`, `--program-performance` | reverb scale and KB Hold latching not compared |
| `compressor_first` | not the firmware's order (D1288) |
| `--chorus-ext40` | about six times the CPU for a difference below -80 dB (D1152) |

- **Why:** the owner prefers the firmware behaviour once it is verified.
- **Alternatives:** flip `--synth-fw-cutoff` with `--synth-stage3` as named in the request (rejected: an ASSUMED unit and a measured regression); flip the unipolar LFO range on the LLE probe alone (rejected: the note asks for two clips first).
- **Impact:** default renders change. Of this set alone, 62 of 384 factory programs move by more than 0.5 dB and one by 3 dB or more (Allround Lead, the Osc Ctrl law); Solo n Walk B3 gains one clamped frame (the compressor detector) and Samba Mk II two clipped samples (the stream edges). The full tables are in the pull request. The 17-clip guard was not run on these switches. The owner waived it for this pull request on 2026-12-23 ("Vale no #1314 também"), reported by the coordinating session; the session that made the change did not receive it from the owner directly. A run of an earlier head by the owner's account (3.5006 to 3.5712, lower is better) traced `lead_crunch`, `leaky_stabs` and `phat_3osc` to the unison weights default (`--legacy-synth-unison-weights` gives the base render back) and found `ag_zap_saw` outside the reach of any flag, because `ag_synth` renders it. The switches waiting for the 17 clips, with the local commands, are listed in [flips-to-validate](../research/flips-to-validate.md).
