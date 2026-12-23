# Mod 2 words of the synth unit against the piano unit

- **Checked:** 2026-12-23
- **Sources:** the committed ARM captures [data/fx-type-words.csv](data/fx-type-words.csv) (words at a `kFx2Type` change) and [data/fx-param-fits.csv](data/fx-param-fits.csv) (`kFx2Amt` / `kFx2Rate` at 11 values), OS v1.66; the unit frame rates of [fx-unit-rates](fx-unit-rates.md). Tool: `tools/fx_mod2_unit_words.py`.
- **Question:** by default the port plays the piano unit's Mod 2 words on every layer. [fx-mod2-validation](fx-mod2-validation.md) found words that differ on the synth unit (CHOR variation, VIBE, SPIN variation, the ENS depths). Does a synth layer need them?

## 1. Result

| Class | Type-change writes | Amt / Rate samples | Meaning |
|---|---:|---:|---|
| Same word | 72 | 431 | rate independent, or a per call quantity (all units make one call a DSP pass) |
| Exactly twice | 19 | 196 | a delay or swing in frames: the same duration at `2F` |
| Filter coefficient | 20 | 0 | the same corner frequency at the unit's own rate |
| Other | 0 | 0 | none |

A unit can write one offset more than once at a type change; every write is compared, in capture order. The doubled words are within 1e-6 of twice the piano word (the ARM rounds each unit on its own).

- CHOR: the delay targets and swings. FLANG: the swing and centre. CHOR variation: the two delays.
- ENS: `c[2..4]` from amount 15 (equal at 1 and 2).
- SPIN variation: the four values of the second voice and the tap offset.

## 2. The filters

CHOR variation (`c[7..20]`), VIBE (`c[-21..-8]`) and SPIN variation (`c[15..18]`) hold first order sections. Each coefficient is the pole `a = (1 - t) / (1 + t)`, `t = tan(pi fc / fs)`, its negative, or `(1 -+ a) / 2`. Both units give the corner to the last bit of the check (2e-6):

| Types | Corners |
|---|---|
| CHOR variation, VIBE, VIBE variation | 300 Hz and 1,300 Hz |
| SPIN variation | 1,200 Hz |

## 3. What follows

- VERIFIED: every word the ARM writes to a synth unit's Mod 2 is the piano word, or the piano word converted to twice the frame rate. For what the ARM writes, a synth layer needs no words of its own.
- **The port does not rescale every delay.** `FwLawStage` has an empty delay list for `SPIN` (types 10, 11), so its tap offsets stay in DSP frames and are 1.106 times short at 48 kHz, on every layer. `CHOR`, `FLANG`, `VIBE` and `ENS` (exact laws) are rescaled.
- **One static image word is not converted** (word equality from [fx-mod2-unit-port](fx-mod2-unit-port.md), not reproduced here): the `VIBE` tap (-600) is the same on the synth and piano units. The routine uses it as a raw ring offset (`fx/fw_vibe.rs`), so it lasts half as long on a synth layer.
- The `ENS` words `c[6]`, `c[7]`, `c[10]` (-167) are also the same on both units, but they multiply the depth (`tap = c[6] depth - 2 +- lfo depth`, `fx/fw_ens.rs`). The synth unit's doubled `c[2..4]` doubles the tap in frames, so the duration is kept (test `the_ens_taps_scale_with_the_depth_words`).
- The filter words are **not** rescaled by the port: it runs the 43,402 Hz coefficients at the host rate, so at 48 kHz the corners sit 1.106 times high (332, 1,437 and 1,327 Hz). This holds for every layer without the opt-in `--fx-mod2-fw-rate` ([fx-mod2-fw-rate](fx-mod2-fw-rate.md)).
- Organ words equal the piano words, except ENS `c[2..4]` at amounts 1 and 2 and the CHOR delay targets at amounts 0 and 1 (where the effect is dry). The organ unit also skips the zero the others write before the two CHOR delays at a type change.

## Limits

- The captures show what the ARM writes. The static words of each unit's image row are not compared here; [fx-mod2-unit-port](fx-mod2-unit-port.md) compares them and ports the synth unit's own words behind `--fx-mod2-unit-words`; of the differences it reports, only the `VIBE` tap changes a duration (s3).
- The type-change captures hold only words that differ from the ARM's copy at that moment.
- No hardware recording.

## Implications

- OQ21a: the ARM writes need no per unit words; the static `VIBE` tap does ([fx-mod2-unit-port](fx-mod2-unit-port.md)). The hardware clips stay open.

## Follow-ups

1. Retune the Mod 2 filter words to the host rate, opt-in.
2. Rescale the `SPIN` tap offsets to the host rate, opt-in. Running the stage at the frame rate ([#1309](https://github.com/ymatrix1/nd-matrix-1/pull/1309)) covers both.
