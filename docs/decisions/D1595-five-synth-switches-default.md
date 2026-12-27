### D1595. Four of five approved synth switches are on by default; unison sync stays opt-in

- **Status:** accepted 2026-12-25; amended 2026-12-26 (the filter-off part of Filter Drive is opt-in).
- **Decided by:** the repo owner, 2026-12-25 (local), asked in the orchestrating session "Do I turn on the five synth switches (variant B) by default?": "You can turn them on" (translated from Portuguese). The owner had been told: the mean of the 17 hardware clips goes from 3.782 to 3.521 with the five (lower is better; measured on the owner's PC at `main` `d68af1194`), and 4.589 with the cutoff switch added; `leaky_stabs` gets worse (1.61 to 2.68); some programs change level a lot (`Glow Chords Whl` about +35 dB, `Short Chords` +12, `Danceflr Peak MW` +16, `Synth Clarinet` -8); A/B listening files were sent. On 2026-12-26 the owner said, as relayed by the coordinating session: "you can turn on everything that is validated" (translated from Portuguese); the same message asked that `ASSUMED` or `EMPIRICAL` parts, the Drive stage on a layer whose filter is off among them, stay opt-in unless verified against the LLE.
- **Context:** `--synth-fw-fm` (D305), `--synth-unison-sync`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` (D177) were opt-in. The D22 guard numbers above are the owner's; the clips are not in the repository and were not scored again here, and no number exists for the four switches without unison sync. `--synth-fw-cutoff` is examined in pull request 1589. After the approval, [synth-lane-phases](../research/synth-lane-phases.md) found that the chip starts Unison voices in phase only on the first note after a load, while `--synth-unison-sync` does it on every note (about 5 dB at the onset of later notes). Its recorded cost on the clips: `leaky_stabs` 1.61 to 2.74 ([guard-17-states](../research/guard-17-states.md)); `ZigZag Arp J3` +14.7 dB in an earlier sweep ([flips-to-validate](../research/flips-to-validate.md)).
- **Decision:** `--synth-fw-fm`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` are on by default in the engine, `FirmwareOptions::default` and `--firmware-all`, so in the app, the plugin, the CLI and the tools. Opt-outs: `--legacy-synth-fw-fm`, `--legacy-synth-filter-drive`, `--legacy-synth-lfo-unipolar`, `--legacy-synth-stage3`, all covered by `--legacy-all`. The old opt-in spellings stay accepted. `--synth-unison-sync` stays opt-in (no opt-out needed). `--synth-fw-cutoff` stays off. A bare `SynthLayer::legacy` has all four off.
- **Why:** the owner approved the set; the task that carried the approval asked that a switch stay opt-in when it holds a part the owner was not told about that moves levels. The unison finding is such a part.
- **Alternatives:** flip all five as approved (one default to change if the owner prefers it after reading the finding); flip with `--synth-fw-cutoff` (rejected: 4.589); keep `--synth-filter-drive` opt-in (rejected: it is the switch as approved, and no program crashes, goes silent or starts to clip).
- **Rule on ASSUMED parts:** [orchestration-notes-2026-12](../research/orchestration-notes-2026-12.md) section 2 records from chat that `ASSUMED` or `EMPIRICAL` behaviour stays opt-in (a snapshot, not a source of truth). Read strictly it would keep all four switches opt-in. The approval names these switches and the task asked for their `ASSUMED` parts to be listed, not held back, so they are on; the owner can overrule that.
- **Amendment 2026-12-26:** `fw_voice_drive` no longer runs on a layer whose filter is off. It did with the curve of the stored filter type, which was `ASSUMED`, and the two factory programs with every synth layer off that it moves (`Marcus Solo J3`, `Cute Orchestra`) get further from the LLE with it. Opt-in `--synth-drive-filter-off`. The row "the stage runs with the filter off" below no longer turns on.
- **LLE check 2026-12-26:** one note (MIDI 60, velocity 100) per factory program, native against the LLE with the v1.66 update file named (`NS4_WAVE_TABLES`), one switch on at a time against `main` with all four off (`tools/lle_census_variants.py`, [synth-five-default-sweep](../research/synth-five-default-sweep.md) section 8). "Closer" and "further" count programs whose excess over the census limits moves by more than 0.1.

| Switch | Programs moved | Closer | Further | Reading |
|---|---:|---:|---:|---|
| fw-fm | 22 | 17 | 1 | confirmed by the LLE |
| stage3 | 32 | 23 | 1 | confirmed by the LLE |
| lfo-unipolar | 17 | 8 | 6 | more closer than further, not decisive |
| filter-drive | 77 | 28 | 29 | neutral: the LLE neither confirms nor refutes it |
| unison sync | 0 | 0 | 0 | no effect with the update file (the lanes keep the channel phases); stays opt-in |

`--synth-filter-drive` stays on by the approval of 2026-12-25, which named it; the check of 2026-12-26 does not add to it.
- **ASSUMED and EMPIRICAL parts that turn on:**

| Switch | Part | Tag |
|---|---|---|
| fw-fm | Level: the stage gain times the shared `0.4 x` stage convention (D140) | EMPIRICAL |
| fw-fm | Stage rate of 4 samples per pass (D440) | EMPIRICAL |
| fw-fm | Linear resampling to the host rate, no anti-alias filter | ASSUMED |
| fw-fm | Operator phases start at zero (`--synth-fm-phases` stays opt-in); the oscillator envelope shape is the engine's | ASSUMED |
| fw-fm | Curve words outside `0xE0900..0xE0A68` read 0 | ASSUMED |
| filter-drive | Saturation curves fitted to the two tables (max error 0.0025 and 0.0053 of full scale) | EMPIRICAL |
| filter-drive | Polarity of the filter output; voice gain and type factor after the stage; no chip oversampling | ASSUMED |
| filter-drive | Chip units for FM and WAVE stages; samples keep their native level into the stage | ASSUMED |
| filter-drive | The stage runs with the filter off, with the curve of the stored filter type (opt-in since 2026-12-26, `--synth-drive-filter-off`) | ASSUMED |
| filter-drive | Ladder24 makeup gain needs `NS4_WAVE_TABLES` (without it 1.0); the resonance peak shape above knob 79 is off (-2.2 dB at 127) | open |
| lfo-unipolar | The words and range are VERIFIED, but the LLE never played a running LFO and no hardware clip was scored on it | ASSUMED (audible result) |
| stage3 | Words and equations at `2F` are VERIFIED; the host rate form is within 1.7 dB rms on 8 of 9 settings, 4.0 dB at cutoff 59 with full resonance | EMPIRICAL |

- **Impact:** over 384 factory programs (2026-12-27) 99 move more than 0.5 dB, 33 by 3 dB or more, 14 by 6 dB or more, in both directions ([synth-five-default-sweep](../research/synth-five-default-sweep.md)). Beyond what the owner was told: `--synth-filter-drive` changes 171 programs because Ladder24 runs the stage at Drive 0 too; several programs get quieter by more than `Synth Clarinet` (`Gray Pad Whl` -11.8, `Pillow Fight` -10.9, `Dyn FM Keys` -9.1 dB); without unison sync `Short Chords` and `ZigZag Arp J3` move less than in the approved set; the worst case bench costs about 7 points more of one core. `Glow Chords Whl` reads +22.0 dB and `Danceflr Peak MW` +13.4 in this sweep (its notes and velocity are not those of the owner's figures). No crash, NaN, silent or newly clipping program. With the four opt-outs all 384 match `main`. The `engine` and `synth` golden segments and the plugin hash are re-recorded on Linux.
