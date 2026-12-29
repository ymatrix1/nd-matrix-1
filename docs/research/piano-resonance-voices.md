# String Res resonance voices of the ARM

- **Checked:** 2026-12-25
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` and SRAM in the unicorn harness; SMP image (`tools/ns4_dsp_images.py`, `tools/ns4_dsp_raw.py --sram`, listing by `sharc-disasm`); factory `.npno` files from the v1.66 backup; `tools/arm_piano_resonance_voices.py`.
- **Question:** which voices does String Res add at a strike, and do they need data the sample DSP holds? Follows [piano-string-res](piano-string-res.md) s5.

## 1. The DSP levels

| Item | Result | Tag |
|---|---|---|
| Writer | The SMP ISR at `0x380DD8..0x380F04` writes the 114 word ring at DM `0x92772` from the per voice gain ring at `0x9268E` | VERIFIED (listing) |
| Byte | A log compressor: leading zero count times 6 plus a table of the mantissa, so a level in dB | VERIFIED (listing); the table was not evaluated |
| ARM use | `0xC00B6B34` returns byte + 100 (0 below -99). The job walks the sounding resonance voices and stops at the first above 30, to reuse quiet ones when more than half of the pool is quiet | EMPIRICAL (listing) |
| Effect on a new voice | **Decides whether there is one** (s7). Keys, positions and gains below were read with a quiet word (`0x009C009C`); with a loud word the job builds no voice | VERIFIED (run, corrected 2026-12-27) |

The port does not use the DSP levels, so it adds voices on strikes where the firmware adds none (s7).

## 2. The voices

Job `0xC00AE174`, run on a strike of key `S` with keys held, pedal up, String Res on and the file byte `0x54B` set.

| Voice | Law | Tag |
|---|---|---|
| Held key `H`, `H < max(S, 64)`, `H` below the first undamped key | normal (layer 0) stroke of `H` at position 210, level index `X = 210`, gain `0.25 ((r >> 3) / 127)^2` with `r` the internal velocity of the strike; rise 100 ms | VERIFIED |
| Partial `p` of `S`, for the held keys whose interval `H - S` the table gives to `p` | stroke of key `S + semitones(p)` (plus `cents(p)`) at `T' = T - T/3 + 75`, `X = T'`, `T` the strike's position; gain `3/16 * level / sqrt(n) * sum(w(H - S) * 10^((H - 60) / 80))`; rise from the table (10 ms for partial 0, 200 ms above) | VERIFIED (keys, positions, gains); the pitch offset is read from the request and one descriptor match |
| `level` | word `0xC0539584`: menu `Piano String Res Level`, file byte `0x5CD` and Soft timbre (s6) | VERIFIED (-6 to 6 dB) |

The interval table (31 entries of 12 bytes, `bank0_CODE` `0x2A7438`, v1.68 `0x2A77A0`) and the partial table (11 entries of 16 bytes after it) are read at runtime from the user's OS update file (D128) and are not stored in the repository.

## 3. Per sound bytes

| File offset | Meaning | Checked on |
|---|---|---|
| `0x439` | first key without a damper (the ARM's bound plus one): 88 to 92 | 10 grands and uprights |
| `0x5CD` | signed dB of the partial voices: grands 0, uprights -6, Felt -2 | same |

## 4. Check

| Run | Result |
|---|---|
| `tools/arm_piano_resonance_voices.py`, 16 scenarios on Velvet Grand, Royal Grand 3D, Astoria Grand, Felt, Amber and Black Upright | 16 of 16 on each: same keys, gains within 0.1 %, positions 93 and 210 |
| Start levels on Velvet Grand | engine `resonance_stroke` equals the ARM's within 1 LSB of Q23 (test `velvet_grand_levels_equal_the_arm`) |
| Default render | `render_hash` identical to `main` |

```bash
uv run --with unicorn python tools/arm_piano_resonance_voices.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Grand/Velvet Grand Med 6.1.npno"
```

## 5. What the engine adds (ASSUMED, not run on the ARM)

| Input | Engine |
|---|---|
| Keyboard zone crossfade gain | a partial voice takes the strike's gain, a held key's voice the gain of that key's strike |
| Soft pedal (D279) | the voices use the lowered velocity, as the strike's own voices do |
| Timbre gain (`--firmware-piano-timbre`) | not applied to these voices (the Soft level offset of s6 is, with or without that switch) |

## 6. The level word (2026-12-26)

The retarget `0xC00C07D8` (run on a timbre change) and the menu handler `0xC011C890` write

`L = trunc(10^((menu + file + soft) / 20) * 2^23)` at `0xC0539584 + 4 layer`

| Term | Source | Value |
|---|---|---|
| `menu` | `[core + 0x354]` | -6..6 dB |
| `file` | `[core + 0x358]` = signed byte `0x5CD` of the loaded `.npno` | 0, -2, -6 dB (s3) |
| `soft` | `[core + 0x35C]`, set for timbre mode `0x19` (Soft on classes 5 and 6) | -3 dB, else 0 |

`0xC00C06D4` then gives the gain of one partial's voice: `min(floor(floor(floor(sum t / 2^23) 3 / 16) L / 2^23), 0x7FFFFF)`, with `sum` the Q23 terms `weight * 10^((H - 60) / 80)`, `n` their count and `t = floor(2^23 / sqrt(n))` (15 entry table). The held keys' own voices do not use `L`.

| Check | Result | Tag |
|---|---|---|
| Level word, Velvet Grand (file 0) and Felt Upright (file -2), menu -6..6, timbre off and Soft | equals the law | VERIFIED (run) |
| Level sum on 600 random term lists | 600 of 600 words equal | VERIFIED (run, chosen inputs) |
| Engine port `piano/resonance_voices/level.rs` | level words within 1 LSB (the menu gain is `f32`), gain words equal | VERIFIED (tests `level_words_equal_the_arm`, `gain_words_equal_the_arm`) |

The equality with the ARM's fixed point is proven for the sum, not for how each term `weight * 10^((H - 60) / 80)` is built (the engine truncates an `f64` product; the ARM's per-key words were not compared).

Change to the opt-in path: before, Soft timbre did not move these voices; now a grand or upright set to Soft has its partial voices 3 dB lower (partial gain at menu 0, file 0: `x` before, `0.708 x` after). Other settings give the same gain up to the fixed point truncation. The 1.0 cap now applies before the keyboard zone gain.

```bash
uv run --with unicorn --with numpy python tools/arm_piano_string_res_level.py \
    target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --cache target/keydown.snap \
    --ns4b "<backup>.ns4b" --npno "Piano/Upright/Felt Upright Lrg 6.2.npno"
```

## 7. The levels decide whether voices are added (2026-12-27)

The job walks a list of pool voices, reading each one's level, and stops at the first above 30 (-70 dB). If the quiet run is not longer than half the pool it returns without building (listing `0xC00AEA0C..0xC00AEA64`, v1.66).

ARM harness, the 16 scenarios of s4 on White Grand:

| Word every level read returns | Scenarios matching the law | Tag |
|---|---|---|
| `0x009C009C` (quiet) | 16 of 16 | VERIFIED (run, `--level-word 0x009C009C`) |
| `0x00000000` (loud) | 2 of 16; the five printed one by one build no voice | VERIFIED (run, `--level-word 0`) |

Full machine (`lle_engine_run`, ARM and sample DSP together, factory program `White Grand`, keys 48 52 55, then 72; `--smp-bus-tap --live-return`). Counts are calls of `0xC00AEA3C` (voice levels walked) and `0xC00C06D4` (partial voices summed):

| Played | Walked at the last strike | Partial voices added by it | Tag |
|---|---|---|---|
| Three held keys struck together, 72 struck 0.3 s or 2.9 s later | 1 | 0 | EMPIRICAL (run) |
| Keys 48, 52, 55, 72 one at a time, about 0.1 s apart | 3 | 0 | EMPIRICAL (run) |
| Key 48 alone, 72 struck 0.3 s later | 111 | 1 | EMPIRICAL (run) |

- The strikes of the held keys walk the whole quiet pool and build voices (3 partial sums over the chord).
- The sample DSP fills the ring while voices sound: silent bytes read `0xA0`.
- **Harness gap found and fixed:** `--live-return` fetched a word only after the ARM's first read of it, which therefore answered 0, a loud level. The job then stopped on every strike and built nothing. The ring is now fetched from the start (`live_return.rs`).

```bash
lle_engine_run --dir WORLD --runs 1 --ticks 11000 --keep-boot-ports --volume 127 --fx-reverb off \
    --library "White Grand XL 6.3.npno" --library-layer a --library-bind-after 200 \
    --npno "White Grand XL 6.3.npno" --smp-bus-tap --live-return \
    --note-on 1500:48:90 --note-on 1500:52:90 --note-on 1500:55:90 --note-on 9000:72:90 \
    --arm-count 0xc00aea3c --arm-count 0xc00c06d4
```

`WORLD` holds the SMP and FX images and an EEPROM with the program (`build_world` of `tools/synth_voice_stage.py`). Run once ending before the strike and once after it, and take the difference.

Not traced: the order of the walked list, which decides which voice stops it. Without it the engine cannot reproduce the rule.

## 8. The voices when a held key is let go (2026-12-27)

`tools/arm_piano_resonance_voices.py` lets the held keys go one at a time after the strike and reads every ramped gain write (`0xC00B5C98`) of the partial voices.

| Finding | Tag |
|---|---|
| Each voice whose set of held keys shrinks is moved to the s2 gain of the keys that remain (`sum / sqrt(n)` again); a voice with none left moves to 0 | VERIFIED (run: 11 releases, 11 match within 0.1 %, on Velvet Grand and Felt Upright) |
| The move takes 100 ms, also for partials whose rise is 200 ms (partial 12) | VERIFIED (run) |
| The move is linear from the current gain | VERIFIED (listing: `0xC00B5C98` writes a constant step and bounds) |
| Releasing the struck key writes nothing to these voices | VERIFIED (run: 2 release scenarios) |
| With the damper pedal down nothing is written until the lift; a sostenuto-held key counts as held | VERIFIED (run: 4 pedal scenarios, CC64 and CC66) |

Port (`piano/resonance_voices`): `retarget_struck_resonance` runs on a key release, a damper lift and a sostenuto lift. Before, the engine ended a struck key's voice only when all its keys were up, with a 22 ms exponential.

## 9. Strikes under the damper pedal (2026-12-27)

The job is an entry of a deferred queue (`0xC00AF178` adds it, the timer callback `0xC00BD33C` runs it). While the damper pedal is down the entry waits.

| Finding | Tag |
|---|---|
| The job of a strike made under the pedal runs at the lift; several run in strike order, one per key (the latest strike) | VERIFIED (run, listing `0xC00AF200..0xC00AF224`) |
| It builds the struck key's voices only. No held key gets a voice of its own. It builds also when the struck key is already up | VERIFIED (run) |
| The keys it counts are those held at the strike: the queue also holds the releases, in order, so a key let go after the strike moves the voice as in s8, even when pressed again before the lift, and one struck after it does not count | VERIFIED (run) |
| Gains as in s2; the rise takes the fourth word of the partial table (100 ms for partial 0, 600 ms for partial 12) | VERIFIED (run) |
| The stroke level is multiplied by `(w / (2^23 + 256))^(1.8375 ms)`, `ms` the time the strike waited (request word `0x88`, code `0xC00A9C34..0xC00A9CC4`) | VERIFIED (run: 105, 1005 and 4005 ms) |
| `w` is the `u32` at stroke record byte `0x2E` (in front of the table at `0x36`), its decay halved for voice kind 2: `u32 + (2^23 - u32) / 2` (`0xC00A8650..0xC00A866C`). Velvet Grand keys 60, 67, 72, 79: decays 185, 210, 233, 267 carried as 93, 105, 117, 134 | VERIFIED (listing, run, test `velvet_grand_levels_equal_the_arm`). The port first used the table rate of the note (201 at key 72 against 117), so a waited voice was too quiet |
| With CC64 = 64 the job runs at the strike | EMPIRICAL (one run) |

`tools/arm_piano_resonance_voices.py` runs eight such scenarios, a restrike among them, and checks the job order. Port: `piano/resonance_voices/lift.rs`; before, a strike under the pedal got no voices, and a half pedal blocked them too.

ASSUMED: a change from full to half pedal runs the queue.

## 10. Validation against the LLE (2026-12-27)

**Why the chord of section 7 has no C5 voice in the LLE.** `--arm-count` on the chord alone and with the strike: the strike adds one job call (`0xC00AE174`) and one level read (`0xC00AEA3C`), and no voice build (`0xC00AEC18`, `0xC00AEE70`), on Astoria, White Grand, Amber and Felt. The first voice walked is loud, so the job stops (section 7 rule). After one held key the same strike walks 111 voices and builds both. EMPIRICAL (runs with the s7 command and `--arm-count` of those addresses; no committed test).

What the chord residue is: it is zero (-133 dB) without `--live-return` and repeats exactly between runs, so it is a change to the chord's own voices at the strike. Not traced.

**The walk order** is not a list of resonance voices: `0xC00AE9F8` calls `0xC003DDC0`, which builds it from every sounding voice (`0xC0540930`) with a sort word at voice `+8` from its flags, ages and level fields, the allocator's steal priority. VERIFIED (listing, partial). Not ported: the engine keeps none of those fields.

**The gain scale.** A normal strike writes slew gain 0.25 to its own voice (`0xC00A9E40`), the gain the engine plays as 1.0. The port used the resonance gain words as absolute, so every resonance voice was 4 times (12.04 dB) low. VERIFIED (run, `tools/arm_piano_resonance_voices.py`); fixed.

**Comparison.** One held key, then a strike (velocity 90), effects off, the factory program's piano. Signal = both - held only - strike only, 180 ms after the strike, dB under the strike. `lle_engine_run --live-return`; native `lle_census_native --firmware-piano-resonance-voices`. EMPIRICAL (LLE, not hardware).

| Sound | Held, struck | LLE | Native, before | Native, after |
|---|---|---:|---:|---:|
| Astoria Grand | 48, 72 | -20.9 | -32.6 | -20.6 |
| Astoria Grand | 48, 60 | -19.6 | -31.3 | -19.2 |
| Astoria Grand | 55, 67 | -19.1 | -30.8 | -18.8 |
| White Grand | 48, 72 | -21.6 | -33.4 | -21.4 |
| White Grand | 48, 60 | -18.2 | -30.1 | -18.1 |
| White Grand | 55, 67 | -18.1 | -29.9 | -17.8 |
| Amber Upright | 48, 72 | -27.6 | -39.3 | -27.2 |
| Amber Upright | 48, 60 | -25.7 | -37.1 | -25.1 |
| Amber Upright | 55, 67 | -23.8 | -35.3 | -23.3 |
| Felt Upright | 48, 72 | -24.8 | -35.2 | -23.2 |
| Felt Upright | 48, 60 | -23.2 | -35.1 | -23.0 |
| Felt Upright | 55, 67 | -20.1 | -31.8 | -19.8 |

The default engine (12 resonators) gives -128 to -131 dB in every case.

Not compared with the LLE: releases (section 8), the pedal lift (section 9), chords where the walk rule builds nothing (the engine builds there), and any recording.

## Implications

- `--firmware-piano-resonance-voices` plays these voices; the 12 modal resonators are then silent. Default off.
- Nothing was compared with audio from an instrument or with the LLE.

## Follow-ups

1. ~~The rebuild at the pedal lift~~ Ported (s9). Whether a sounding voice then decays at its rate word is not traced: the engine holds it.
2. The reuse of quiet voices (s1) and the walk order (s10). Until then the engine adds voices on chords where the firmware adds none; both are needed before `--firmware-piano-resonance-voices` can be a default.
3. The release of a held key's own voice: the port uses the key's ordinary release.
4. A/B by ear or against a recording before any default change.
5. ~~Add damper lift, sostenuto and struck-key release scenarios to the tool~~ Done (s8).

## 7. The LLE as oracle (2026-12-27)

- **The LLE only runs the job with the live return** (`--live-return`, the `lle_engine_run` default since D2033). Without it the DSP level read `0xC00B6BB0` gets no answer and `0xC00AEA94` is called 0 times; with it, 3 times (`--arm-count`, Astoria Grand, keys 48 52 55 held, 72 struck). So the factory censuses never exercised String Res. VERIFIED (run).
- **Method:** the resonance signal is (held and strike) minus (held only) minus (strike only), the strike-only render shifted by the best whole lag, in the 180 ms after the strike. Level in dB under the strike.

| Sound (factory program, effects off) | LLE | `--firmware-piano-resonance-voices` | 12 resonators (default) |
|---|---:|---:|---:|
| Astoria Grand | -35.4 | -32.8 | -97 |
| Amber Upright | -46.6 | -39.9 | -108 |
| Felt Upright | -49.9 | -35.6 | -96 |

EMPIRICAL (one chord, three sounds).

| Finding | Tag |
|---|---|
| The default resonators add about nothing to this chord: String Res is close to inaudible by default | EMPIRICAL |
| The LLE signal carries the held keys' harmonics (C3, E3, G3). The native one is led by C5, the struck key's voice. The ARM harness builds that voice for this chord (key 72, position 93, gain word 788296, equal to the engine's law), so why the LLE output lacks it is **not found** | EMPIRICAL |
| So the voices are not validated against the LLE and stay opt-in | decision |

**Superseded by section 10:** the job builds nothing at the C5 strike of this chord, so the residue compared above is not a resonance voice.
