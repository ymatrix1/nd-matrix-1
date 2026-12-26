# Piano Dyn Comp and Soft Release in the ARM

- **Checked date:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 ARM image under the unicorn harness, the 38 `.npno` files of the v1.66 factory bank. Nothing was checked on hardware.
- **Question (OQ73, bean `ns4-pn7u`):** how does the firmware gate Dyn Comp and Soft Release, and what does Soft Release do on electric pianos?

Tags: VERIFIED = reproduced by a committed command. EMPIRICAL = read from the listing, measured indirectly, or run with a one-off script that is not committed. ASSUMED = no evidence.

## 1. The earlier "Dyn Comp sends nothing" result was a harness error (VERIFIED)

The edit dispatcher `0xC00CC4F0` takes Q16.16 and rounds `(v + 0x8000) >> 16`. The probe passed the raw 0..=3, so every listener read 0. `tools/arm_piano_dyncomp.py` now passes `v << 16`; on Velvet Grand, Dyn Comp 3 then changes level words at note-on (9 differing values against 7 of run noise).

The "silent" rows for `kAcoustic` and `kDynComp` in [piano-dsp-path](piano-dsp-path.md) come from the same style of run and should not be relied on. They were not re-run here. D450 rested on the old result.

Piano listener `0xC011A87C`: `0x157` kAcoustic sets `core+0x360` (Soft Release, values 2 and 3) and `core+0x352` (String Res, values 1 and 3); `0x15E` kDynComp sets `core+0x20`.

## 2. Dyn Comp

| Item | Result | Tag |
|---|---|---|
| Gate | Off with no sound, with a library version below 6, or on class 7 (Harpsichord). Clavinet (class 4) takes it | EMPIRICAL (forced version 5 and French Harpsichord in one-off runs; the compare is read from the listing) |
| Version | Loader code for word `0x464` is 6. All factory files carry `0x464` at file offsets `0x30`, `0x42` and `0x648`; which one the loader reads is not traced | EMPIRICAL |
| Law (routine `0xC00AA63C`) | `X = clamp(b + (((128 - a) * T) >> 7), 0, 249)`, `(a, b)` = Off (19, 0), 1 (38, 5), 2 (57, 10), 3 (76, 15) | EMPIRICAL, 52 of 52 level calls (Velvet Grand note 60); same pairs for 38 sounds |
| Effect | Level only; stroke records and rate words do not change. Dyn Comp 3 is about +7.6 dB at velocity 40 and -3.0 dB at velocity 127 | EMPIRICAL |

`X` at velocities 10, 40, 64, 90, 110, 127: Off 151, 100, 66, 34, 11, 0. Dyn Comp 1: 130, 87, 59, 33, 14, 5. 2: 108, 75, 53, 32, 17, 10. 3: 87, 62, 46, 31, 20, 15.

## 3. Soft Release

It acts only when file byte `0x43C` is 1. That byte is 0 on Bright Grand Sml, Studio Grand 2 Med, Black Upright Med, Romantic Upright Med and the three harpsichords. Clavinet D6 has it set but its data is the same both ways.

| File offset | Meaning |
|---|---|
| `0x43C` | 1 = the sound has Soft Release data |
| `0x4C8` | release type: 0 exponential, 1 timed ramp, 2 shaped |
| `0x238 + key` | release code per key |
| `0x2B8 + note`, `0x5CE + note` | key-up level byte, normal and Soft Release |
| stroke record `+0x72`, `+0x73` | release code, normal and Soft Release |

- **Electric pianos (EMPIRICAL):** the release time does not change. The key-up sample gets quieter. All 11 Electric sounds are shaped type, with identical release words off and on; the only extra message difference on EP1 and Wurlitzer 1 is the key-up level word.
- **Key-up level (EMPIRICAL formula):** `F15 = level_q23(max(0, rec[0x5E] + 10 - 2 b))`, 144 of 144 words with the record the ARM used. Note 60, velocity 90, off to on: EP1 -13.8 dB, Wurlitzer 1 -4.7 dB, Velvet Grand -5.7 dB, Bright Grand Sml 0.
- **Exponential release (EMPIRICAL):** the time constant is `44 ms * 2^((code - 46) / 6)` within 1.1 % for codes 20..=70. Classes 1, 2, 3, 5 and 6 take the normal code from record `+0x72`, others from the per-key table (the latter EMPIRICAL). Most acoustics roughly double (Velvet Grand note 60: 46 to 52, 44 to 88 ms).
- **Timed ramp** (DX RubbaTines, DX7, DigiGrand 2, EGrand 3, one Italian harpsichord): with Soft Release it becomes exponential.
- **Shaped** (EP, Wurlitzer, Clavinet): a short S-shaped fall (EP1 note 60: -20 dB in 11 ms). The engine does not model it.

All times assume an SMP update rate of 43,402.34 / 2 Hz (ASSUMED).

## 4. String Res gate byte (D1373)

| Item | Result | Tag |
|---|---|---|
| Field | File byte `0x54B` is kept at `sound + 0x641C` (a run with the byte patched changes that address and `+0x5DA2` only) | EMPIRICAL (one-off run) |
| Gate | `0xC00BD7D0..0xC00BD7E8` calls the job `0xC00AE174` only with the layer's String Res (`core + 0x352`) on and `sound + 0x641C` non-zero; `0xC00AF100` skips on zero too | VERIFIED (listing) |
| Gate, run | With the layer's String Res on, two notes call `0xC00AE174` twice with a non-zero byte and never with zero: Velvet Grand patched to 0 stops calling it, Clavinet D6 patched to 1 starts. Never with String Res off | VERIFIED (run, `tools/arm_piano_string_res_gate.py`) |
| Extra voice | With the byte patched to 0 on Velvet Grand the note-on level calls are the same: the damper-down stroke does not depend on it | EMPIRICAL (one-off run) |
| Factory files with 0 | Clavinet D6, the 11 Electric sounds, DigiGrand 1 and 2, DX RubbaTines, DX7, Hybrid EP, Bright Grand Sml, EGrand 3 Sml, Marimba, Vibraphone (21 of 38) | VERIFIED (file bytes) |

The job is the one `Piano String Res Level` scales ([piano-string-res](piano-string-res.md) s3); its output is not ported. The engine stands 12 invented resonators in its place, so the port silences those for a sound with 0: `--firmware-piano-string-res-gate` (`PianoLayer::firmware_string_res_gate`, default off). That the resonators stand for this job is ASSUMED. `--firmware-piano-string-res` already silences them for every sound.

Factory programs: 52 piano layers in 48 programs have String Res on and a sound with byte 0 (all 21 sounds; `cargo test -p nord-core --lib -- factory_program_census` with the bank present).

`--piano-type-gating` (manual rule: Electric or `Sml`) is unchanged; it misses Clavinet D6, DX RubbaTines, DX7, Marimba and Vibraphone.

## 5. Key-up record (D1373)

The key-up selector `0xC00A22B0` starts at a position `p` that each voice stores at note-on, not at the main stroke's byte `0x33` as D1107 had it.

| Item | Result | Tag |
|---|---|---|
| Stored value | `p = max(selection position, record byte 0x05)` (`0xC00A2130..0xC00A218C`; library versions 2 and 3 store the position alone) | VERIFIED (listing) |
| Selection position | Damper-down voice: the main record's byte `0x33`. Second normal stroke: `T + 20`. Single voice: `T` | VERIFIED (the ARM records below) |
| Which voice | The two voices tie in the score of `0xC003A8E4`, and the first one built (the extra one) wins | VERIFIED from a fresh boot per note |
| Check | Record and `F15` word equal to the ARM in 180 of 180 runs (EP1, Bright Grand Sml, Velvet Grand, Black Upright, Wurlitzer 1; notes 36, 60, 84; velocities 20, 40, 64, 90, 110, 127; String Res on and off) | VERIFIED (`tools/arm_piano_keyup_select.py`; 12 of the words are in `key_up.rs` tests) |
| String Res off | The extra voice is the second normal stroke, so `p` and the record move. Sounds without a damper-down stroke behave so in both states | VERIFIED (same runs) |
| Older voices | With voices of earlier notes still in the slots, the main voice can win the tie: 13 of 180 points of a run that reused one booted machine started from the main voice's `p` (5 of them then picked another record) | EMPIRICAL (one-off run), not modelled |

This closes both differences found earlier: the EP1 and Bright Grand Sml records, and the move with String Res off.

The port is part of the opt-ins that play the firmware key-up record (`--piano-keyup-fw`, `--piano-slew-fw`, `--firmware-piano-soft-release`). The default render does not use it. Against the old start position, the record changes for some note and velocity on 36 of the 38 factory sounds (not Clavinet D6, which has no key-up stroke, or Marimba): 134 piano layers in 117 factory programs (one-off comparison with the old law, not committed).

## 6. Shaped and ramp releases (not ported)

Soft Release itself needs nothing more for these types: a shaped release sends the same release words with it off and on (only the key-up level changes), and a timed ramp turns exponential with it on. Both are in `--firmware-piano-soft-release`. What is missing is their normal (Soft Release off) envelope.

| Type | Finding (EP1 and DX7, note 60, velocity 90, one-off runs) | Tag |
|---|---|---|
| Shaped | The note-off writes `F11 = 0`, `F14 = 0x3F80E972`, `F12 = 0xBBEABC00`, `F16 = 1.0` on the note's records: `u` starts at 1 and falls faster each update (`u' = max(F12 + F14 u, 0)`), and the gain is multiplied by `u`. This is the recursion of `smp_slew.rs` | EMPIRICAL |
| Shaped | The two words are not stored in the ARM image; the ARM computes them. The law over release code, key and sound is not traced | open |
| Timed ramp (traced later: [piano-ramp-release](piano-ramp-release.md)) | The note-off writes `F16 = 1.0` (hold) on the note's record and nothing in the next 0.5 s of the harness ends it | EMPIRICAL, mechanism unknown |

Not ported: one pair of words for one note is not a law, and a fitted shape would be invented. Factory programs that use these sounds: 73 layers in 69 programs (shaped), 9 in 9 (ramp); of the 5 programs with Soft Release on, one uses a shaped sound and none a ramp.

## 6. The law checked again, with the key-up (2026-12-26)

`tools/arm_piano_dyn_comp_levels.py`. The layer core byte `+0x20` is 1 for Off and 2 to 4 for Dyn Comp 1 to 3.

| Item | Result | Tag |
|---|---|---|
| Note-on level words | 208 of 208 on Velvet Grand, Amber Upright, Wurlitzer 1 and Clavinet D6 (13 velocities, 4 settings) within 2 LSB of Q23 | VERIFIED |
| Harpsichord (class 7) | the law applies, together with the `X >> 2` shift: 12 of 12 on French Harpsi. s2 read the gate as off | VERIFIED |
| Key-up | `X = max(0, 5 - (X_dc(T) - X_off(T)) / 2)`, truncated (listing `0xC00AA63C..0xC00AA6CC`): 63 of 64 words on Black Upright and Velvet Grand; the other read the same as the model when repeated | VERIFIED |

## Implications

- `--firmware-piano-dyn-comp-law` (`PianoLayer::firmware_dyn_comp_law`) ports section 2. Default off.
- `--firmware-piano-soft-release` (`PianoLayer::firmware_soft_release`) ports the key-up table and, for the engine envelope, the release codes: the ratio of soft to normal time on the engine's 80 ms (the base is ASSUMED). Default off. The `--piano-slew-fw` envelope is not changed by it.
- `--firmware-piano-string-res-gate` ports section 4. Default off.
- Reproduce: `cargo test -p nord-core --lib -- npno_level velocity_curve fw_laws gating` (factory words when the bank is present), `tools/arm_piano_dyncomp.py live`, `tools/arm_piano_keyup_select.py`.

## Follow-ups

- Hardware clip: one v6 grand, soft and hard notes, Dyn Comp off and 3; one EP key release with Soft Release off and on (OQ73).
- Answered: Soft Release at a pedal lift and at half pedal ([piano-soft-release-pedal](piano-soft-release-pedal.md)).
- The shaped words are table entries ([piano-shaped-release](piano-shaped-release.md), ported opt-in). What ends a timed ramp is still open.
- The voice the key-up takes `p` from when older voices are still in the slots.
