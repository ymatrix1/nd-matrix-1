### D1595. Four of five approved synth switches are on by default; unison sync stays opt-in

- **Status:** accepted 2026-12-25.
- **Decided by:** the repo owner, 2026-12-25 (local), asked in the orchestrating session "Ligo as cinco chaves de synth (variante B) por padrão?": "Pode ligar". The owner had been told: the mean of the 17 hardware clips goes from 3.782 to 3.521 with the five (lower is better; measured on the owner's PC at `main` `d68af1194`), and 4.589 with the cutoff switch added; `leaky_stabs` gets worse (1.61 to 2.68); some programs change level a lot (`Glow Chords Whl` about +35 dB, `Short Chords` +12, `Danceflr Peak MW` +16, `Synth Clarinet` -8); A/B listening files were sent.
- **Context:** `--synth-fw-fm` (D305), `--synth-unison-sync`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` (D177) were opt-in. The D22 guard numbers above are the owner's; the clips are not in the repository and were not scored again here, and no number exists for the four switches without unison sync. `--synth-fw-cutoff` is examined in pull request 1589. After the approval, [synth-lane-phases](../research/synth-lane-phases.md) found that the chip starts Unison voices in phase only on the first note after a load, while `--synth-unison-sync` does it on every note (about 5 dB at the onset of later notes).
- **Decision:** `--synth-fw-fm`, `--synth-filter-drive`, `--synth-lfo-unipolar` and `--synth-stage3` are on by default in the engine, `FirmwareOptions::default` and `--firmware-all`, so in the app, the plugin, the CLI and the tools. Opt-outs: `--legacy-synth-fw-fm`, `--legacy-synth-filter-drive`, `--legacy-synth-lfo-unipolar`, `--legacy-synth-stage3`, all covered by `--legacy-all`. The old opt-in spellings stay accepted. `--synth-unison-sync` stays opt-in (no opt-out needed). `--synth-fw-cutoff` stays off. A bare `SynthLayer::legacy` has all four off.
- **Why:** the owner approved the set; the task that carried the approval asked that a switch stay opt-in when it holds a part the owner was not told about that moves levels. The unison finding is such a part.
- **Alternatives:** flip all five as approved (one default to change if the owner prefers it after reading the finding); flip with `--synth-fw-cutoff` (rejected: 4.589); keep `--synth-filter-drive` opt-in (rejected: it is the switch as approved, and no program crashes, goes silent or starts to clip).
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
| filter-drive | The stage runs with the filter off, with the curve of the stored filter type | ASSUMED |
| filter-drive | Ladder24 makeup gain needs `NS4_WAVE_TABLES` (without it 1.0); the resonance peak shape above knob 79 is off (-2.2 dB at 127) | open |
| lfo-unipolar | The words and range are VERIFIED, but the LLE never played a running LFO and no hardware clip was scored on it | ASSUMED (audible result) |
| stage3 | Words and equations at `2F` are VERIFIED; the host rate form is within 1.7 dB rms on 8 of 9 settings, 4.0 dB at cutoff 59 with full resonance | EMPIRICAL |

- **Impact:** over 384 factory programs 98 move more than 0.5 dB, 33 by 3 dB or more, 16 by 6 dB or more, in both directions ([synth-five-default-sweep](../research/synth-five-default-sweep.md)). Beyond what the owner was told: `--synth-filter-drive` changes 219 programs because Ladder24 runs the stage at Drive 0 too; several programs get quieter by more than `Synth Clarinet` (`Gray Pad Whl` -11.6, `Pillow Fight` -10.7, `Dyn FM Keys` -9.1 dB); without unison sync `Short Chords` and `ZigZag Arp J3` move less than in the approved set; the worst case bench costs about 7 points more of one core. `Glow Chords Whl` reads +22.5 dB and `Danceflr Peak MW` +14.5 in this sweep (its notes and velocity are not those of the owner's figures). No crash, NaN, silent or newly clipping program. With the four opt-outs all 384 match `main`. The `engine` and `synth` golden segments and the plugin hash are re-recorded on Linux.
