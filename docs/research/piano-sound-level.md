# Piano voice level per sound, before the fader

- **Checked:** 2026-12-23
- **Sources:** all 38 `.npno` files of the factory backup (OS v1.66); `tools/piano_sound_bus.py` (LLE SMP layer A bus against `piano_layer_dry`); ARM runs of the boot program on the emulator (SMP level words at DM `0x9252A`); disassembly of the stroke selector `0xC00A2A54`; [smp-slew](smp-slew.md) s6.
- **Question:** why does the native-against-LLE piano level differ from one sound to another?

No hardware capture was used. Nothing was tuned to a clip.

## 1. Method

One factory program with only piano layer A (Bank A, Astoria Grand) has that layer's sound swapped for each of the 38 pianos, so only the sound differs between runs. Key 60 is held. The native render is aligned to the bus by cross-correlation. The gain per window is `10 log10` of the energy ratio, LLE over native. The expected constant is `20 log10(0.4375 / 0.55) = -1.99 dB`: the LLE bus carries `2 x 0.21875 x level x sample`, the native voice `0.55 x level x sample`.

## 2. Result

Gain in the window 10 to 30 ms after the onset, median (range) per class:

| Class | Sounds | Default | Both switches | Both and `--piano-slew-fw` |
|---:|---:|---:|---:|---:|
| 1 | 1 | -8.19 | -2.01 | -1.99 |
| 2 | 9 | -8.27 (-8.56..-7.82) | -2.04 (-2.06..-1.99) | -1.99 (-2.00..-1.98) |
| 3 | 2 | -8.80 (-9.00..-8.60) | -2.07 (-2.09..-2.05) | -1.99 |
| 4 | 1 | -1.99 | -1.99 | -1.99 |
| 5 | 7 | -8.02 (-8.21..-7.77) | -2.03 (-2.04..-2.03) | -1.99 (-1.99..-1.98) |
| 6 | 7 | -7.84 (-8.09..-7.47) | -2.04 (-2.07..-2.00) | -1.99 (-2.01..-1.99) |
| 7 | 3 | +2.36 (+2.29..+2.36) | -2.06 (-2.12..-2.06) | -1.99 |
| 14 | 4 | -2.00 (-2.02..-1.99) | -2.00 (-2.02..-1.99) | -1.99 (-1.99..-1.98) |
| 15 | 2 | -1.99 | -1.99 | -1.99 |
| 16 | 2 | -2.08 (-2.18..-1.99) | -2.08 (-2.18..-1.99) | -1.99 |

Sounds within 0.5 dB of the constant, of 38:

| Window | Default | Both switches | Both and `--piano-slew-fw` |
|---|---:|---:|---:|
| 0 to 10 ms | 9 | 38 | 38 |
| 10 to 30 ms | 9 | 38 | 38 |
| 87.5 to 237.5 ms | 8 | 32 | 38 |

- With the default engine the gain depends on the class: the single-voice classes (4, 14, 15, 16) sit at the constant, the two-voice classes (1, 2, 3, 5, 6) 6 to 7 dB under it, the harpsichords (7) 4.4 dB over it.
- With both switches the later window drifts on 6 sounds (up to 1.42 dB): the native envelope is not the SMP gain.
- With both switches and `--piano-slew-fw` all 38 sounds are within 0.05 dB of the constant in all three windows. The waveform correlation is above 0.94 except the French Harpsichord and the Ital Harpsich 1B Long in the held window (0.73 and 0.90, at the same energy; not examined).

## 3. Causes

### 3.1 The muted extra voice

Classes 1, 2, 3, 5 and 6 start two voices. The firmware writes the ramp of the first one as 0 and the SMP mutes it (VERIFIED, [smp-slew](smp-slew.md) s6). The default engine plays it at its level word. The slew and SMP-unit paths already skip it.

### 3.2 Harpsichord `X >> 2`

The stroke selector computes the velocity word of the level law as:

```text
X = clamp((this[0x28] + this[0x30]) [>> 2 when P[0x44] != 0], 0, 249)      0xC00A2A74 (ldrb), 0xC00A2A98 (asrne)
```

`P[0x44]` read at `0xC00A2A74` on the emulator:

| Sound | Class | `P[0x44]` |
|---|---:|---:|
| French Harpsi 1D | 7 | 1 |
| Ital Harpsich 1B Long | 7 | 1 |
| Clavinet D6 | 4 | 0 |
| Velvet Grand Med | 5 | 0 |
| Ballad EP1 Med | 15 | 0 |
| Marimba | 16 | 0 |

The level method's `X` for French Harpsichord against Clavinet D6, at velocities 1, 10, 20, 30, 50, 64, 75, 85, 90, 95, 105, 110, 115, 118: 42/170, 37/151, 33/133, 29/116, 21/86, 16/66, 13/52, 10/40, 8/34, 7/28, 4/17, 2/11, 1/6, 0/3. All 14 equal `X >> 2`. Since the level index holds `2X`, at velocity 100 under Touch Heavy (the base program) the difference is 44 index steps (`2^(44/60)`, +4.42 dB).

The native law with the shift equals the ARM's SMP word for both probed harpsichords at 4 key / velocity pairs each (test `harpsichord_words_equal_the_arm`, skipped without the backup). It also explains the flat velocity slope of [lle-layer-gain-slopes](lle-layer-gain-slopes.md) for the French Harpsichord (LLE 0.057 against native 0.251).

Stroke selection uses the unshifted position.

## 4. Switches and reach

| Switch | Effect | Factory programs with the class in an enabled piano layer |
|---|---|---:|
| `--firmware-piano-extra-mute` | extra voice not started (classes 1, 2, 3, 5, 6) | 250 of the 272 programs that play a piano |
| `--firmware-piano-harpsichord-touch` | `X >> 2` (class 7) | 3 (`Continuo`, `French Harpsi`, `Forlorn Whl`) |

The counts come from:

```bash
cargo run --release -p nord-tools --bin program_sweep -- B.ns4b --frames 64 > sweep.jsonl
python tools/piano_sound_bus.py --ns4b B.ns4b --census sweep.jsonl
```

- With the extra voice not started, the String Res stroke choice of grands and uprights has nothing to act on at note-on.
- The harpsichord shift also reaches the engine's default key-up sample, which follows the voice amplitude. The firmware key-up level takes its `X` from the note's level meter ([piano-keyup-release-swell](piano-keyup-release-swell.md) s7) and is not shifted here.

Both are off by default and in no bundle (D22); the default render is byte-identical (checked on the Velvet Grand, French Harpsichord and Marimba runs).

### 4.1 Both switches on, over the factory bank (2026-12-24)

Measured before [D1486](../decisions/D1486-piano-and-organ-level-as-the-firmware-sets-them.md) made the muted extra voice the default through the receiver chain, so "old" and "default" below mean the engine of that date, and these numbers are not what a switch changes today. `--firmware-piano-harpsichord-touch` is still opt-in ([D1496](../decisions/D1496-harpsichord-touch-stays-opt-in.md)).

Factory programs, four notes (48, 55, 64, 72) at velocity 100, both switches off against both on (`optin_sweep`):

| Figure | Value |
|---|---|
| Programs whose render changes | 135 of 384 |
| Whole-mix RMS, new minus old, over those 135 | median -3.95 dB, range -6.39 to +3.41 |
| Louder by more than 0.5 dB | 1 (`French Harpsi`, +3.41) |
| Programs with clipped samples | 5 before, 0 after |
| NaN, Inf, silent or panic | 0 |
| `render_hash` | identical (`d6ca2efe...`): no `.npno` level model in its renders |

The sweep renders scene I only, so a piano that plays only in scene II does not move in it.

**Against the hardware clips (estimate, the guard was not run).** `tools/piano_level_guard.py` (D331) needs the clip audio, which was not available. Adding each program's whole-mix change to the default's clip error of [piano-level-decomposition](piano-level-decomposition.md) gives:

| Clip | Default error, dB | Change, dB | Estimated new error, dB |
|---|---:|---:|---:|
| Velvet Grand | -2.2 | -5.7 | -7.9 |
| Felt Upright | -3.4 | -5.4 | -8.8 |
| White Grand | 0.0 | -5.8 | -5.8 |
| Pearl Upright | -3.2 | -5.0 | -8.2 |
| Shimmer Upright | +0.2 | -3.7 | -3.5 |
| Grand Pad | -0.2 | -5.0 | -5.2 |
| Mean absolute | 1.5 | | 6.6 |

The guard fails a change whose mean absolute RMS error gets worse, so this one is expected to fail it. Section 4.2 checks the same programs against the firmware. The voice list is the firmware's; the engine's level unit (0.55) was judged against these clips with the extra voice sounding (D331). The level unit is not changed here.

### 4.2 Hardware-clip programs on the voice bus (2026-12-24)

The program bytes as stored (piano layer A only), note 60: `piano_layer_bus.lle_command` (bus `0x9404E`) against `piano_layer_dry`, aligned and measured with `piano_sound_bus.fit`. LLE minus native, dB, at 0-10 ms / 10-30 ms; correlation 0.98 to 1.00.

| Program | Default | Both switches |
|---|---|---|
| Velvet Grand | -7.93 / -8.01 | -1.99 / -2.04 |
| Felt Upright | -7.64 / -7.47 | -2.00 / -2.05 |
| White Grand | -8.25 / -8.21 | -2.00 / -2.03 |
| Pearl Upright | -7.93 / -8.04 | -1.94 / -2.00 |
| Astoria Grand, Grand Pad | -8.19 / -7.91 | -1.98 / -2.03 |
| French Harpsi | +1.41 / +1.36 | -2.00 / -2.06 |
| Shimmer Upright | -14.04 / -12.83 | -8.46 / -8.11 |

- With both switches the engine is 2.0 dB louder than the firmware at this tap, which is the level unit (0.55 against 2 x 0.21875). No switch is applied twice and no other level term is missing, except on Shimmer Upright.
- Shimmer Upright (Timbre Soft, Dyn Comp on; same sound as Felt Upright), with both switches: with Dyn Comp removed from the program -6.47, with Timbre removed -3.98, with both removed -2.00. `--firmware-piano-dyn-comp-law` covers the Dyn Comp part. `--firmware-piano-timbre` moves it by 0.14 dB only, so the firmware's Soft attenuation here (about 4.5 dB) is not ported (**open**).
- **Reading of the clips.** [piano-level-decomposition](piano-level-decomposition.md) has the default within 3.4 dB of six hardware clips. These switches take about 6 dB off the two-voice programs, so the estimate against the clips gets worse, while the voice bus gets closer to the firmware. The shortfall is therefore after this tap (DSP receiver, FX, master) or in the clips' unknown recording gain (D72); the extra voice was covering about 6 dB of it. This is the gain stage D331 left open (OQ20). It is not fitted here.

## 5. Reproduce

```bash
cargo build --release -p nord-sharc --bin sharc-live
```

```bash
cargo build --release -p nord-tools --bin piano_layer_dry
```

```bash
uv run --with unicorn --with capstone python tools/piano_sound_bus.py \
  --base "factory_programs/Program/Bank A/Astoria Grand.ns4p" --ns4b B.ns4b \
  --fw-dir target/fw_unpacked --eeprom target/oled/eeprom.bin --smp target/oracle/smp.bin \
  --out target/sound-bus
```

Add `--native-flag=--firmware-piano-extra-mute` (and so on) for the other columns. The LLE captures are reused. The default and both-switches columns used a `sharc-live` built at `232947fd5`; Velvet Grand, French Harpsichord, Marimba and Wurlitzer 2 read the same with one built at `f77fa2aaa`. The `--piano-slew-fw` column was rerun on all 38 sounds with `sharc-live` and `piano_layer_dry` built at `d2e16a101` (`main` with D1383): every sound stays within 0.05 dB of -1.99 dB in all three windows.

## Implications

- The part of the native-against-LLE level spread that follows the sound has two causes, both readable in the firmware. The rest is one constant.
- Making either switch the default is the owner's call (D22, [D1403](../decisions/D1403-muted-extra-voice-and-harpsichord-x-are-opt-in.md)). The extra mute lowers most piano programs by about 6 dB in the attack, which also moves the piano against the other engines.

## Follow-ups

1. ~~Which code sets `P[0x44]`~~ the loader stores `class == 7` ([piano-harpsichord](piano-harpsichord.md) s1).
2. Dyn Comp on a harpsichord: the shift is applied after the pair. The ARM level words of French Harpsi change with the setting and match (`dyn_comp_levels_equal_the_arm`, [piano-harpsichord](piano-harpsichord.md)).
3. ~~Whether the ARM shifts the key-up level's `X`~~ it does not; its key-up record selector differs ([piano-harpsichord](piano-harpsichord.md) s2).
4. The level of program settings (the rest of the spread in [piano-layer-b-bus](piano-layer-b-bus.md)), and the later windows under the engine envelope.
5. ~~The harpsichord waveform correlation in the held window~~ one fixed lag and a 0.5 cent pitch offset ([piano-harpsichord](piano-harpsichord.md) s3).
