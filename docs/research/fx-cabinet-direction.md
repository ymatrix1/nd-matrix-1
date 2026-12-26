# Twin, JC and Small cabinets: the default already runs the firmware's

- **Checked:** 2026-12-26
- **Sources:** `crates/nord-core/src/fx/{fw_amp_stage,fw_cabinet,fw_amp_types,amp_eq}.rs`; `tests_cabinet_golden.rs` (oracle); manual v1.6X p.51; bean `ns4-4p0s`.
- **Question:** the bean says our cabinet voicings are `ASSUMED` low-pass filters and about 3 to 5.5 dB brighter than hardware on Twin and Small programs. Is that still the default path, and does the default follow the manual?

## Finding

No. `FirmwareFx::amp` is on by default, so Twin, JC and Small run the firmware drive stage and the measured cabinet FIR (oracle words). The RBJ voicing in `amp_eq.rs` runs only with that switch off.

Gain in dB of the default chain at drive 0 (sine, 48 kHz host):

| Amp | 100 | 200 | 500 | 1k | 2k | 3k | 4k | 6k | 8k Hz |
|---|---|---|---|---|---|---|---|---|---|
| Twin | 1.5 | 0.8 | -2.8 | -10.9 | 5.6 | 14.3 | 13.9 | 14.2 | 0.3 |
| Twin variation | 2.2 | 2.9 | -2.7 | -2.8 | 6.9 | 10.7 | 7.9 | 5.8 | -9.2 |
| JC | -6.1 | -7.2 | -3.5 | -3.9 | 0.0 | 12.6 | 11.4 | -2.9 | 6.1 |
| JC variation | 0.3 | -2.7 | -5.7 | 0.9 | 1.0 | 9.4 | 5.6 | -11.2 | -3.1 |
| Small | -12.0 | -7.8 | -0.6 | -1.2 | 5.1 | 0.9 | 1.2 | 1.4 | -1.6 |
| Small variation | -31.5 | -15.6 | 2.5 | 3.2 | 9.4 | 4.2 | 2.7 | -2.5 | -10.9 |

The direction matches the manual: Twin and JC lift the treble, the variations lift it less, Small is band limited. Pinned by `fx::amp_eq::tests::the_firmware_cabinets_follow_the_manual_direction`. VERIFIED for the organ and piano units; synth chains use the same cabinet unless `--fx-synth-cab`.

## Implications

- No constant to tune: the voicing is the firmware's.
- The old brightness gap was measured against the previous voicing. It has not been measured on the firmware path.

## Follow-ups

1. Hardware: compare the band balance of Twin and Small programs against the video clips (owner's machine).
2. `--fx-synth-cab` (synth units' own cabinet) stays opt-in: the `2F` to `F` step and the kick stand-in are `ASSUMED`.
