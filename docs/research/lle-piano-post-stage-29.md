# The 29 piano programs the post stage made worse (`ns4-pw29`)

- **Checked:** 2026-12-28
- **Sources:** committed census data only: [lle-fx-defaults-census.csv](data/lle-fx-defaults-census.csv) (before, `score_after` / `wet_*_after` / `dry_*`) and [lle-piano-post-stage-census.csv](data/lle-piano-post-stage-census.csv) (after, `score` / `wet_*` / `dry_*` / `level_rel`); stand-in rerenders already recorded in [lle-piano-post-stage](lle-piano-post-stage.md) s4. No local `.reference/` or `NS4_LLE_DIR` was present in this worktree, so no new live LLE renders were run.
- **Question:** For each of the 29 piano programs that got worse by more than 0.25 in score after D1768 ([lle-piano-post-stage](lle-piano-post-stage.md) s4), how much of the delta is median rescoring versus a real metric change, and what is the cause?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Score formula and medians

Verified against all 384 rows of both CSVs (0 mismatches above 0.03):

```text
score = max(|level_rel| / 3.0, |wet_colour| / 4.0, |wet_tail| / 10.0, |wet_width| / 10.0)
```

| Config | Before median (dB) | After median (dB) | Shift (dB) | Evidence |
|---|---:|---:|---:|---|
| `fw` | 10.1 | 8.8 | -1.3 | After recovered exactly from `wet_level - level_rel` (all 301 rows); before gives 0/296 above 0.03 at 10.1–10.2 (137/296 at 10.0, 141/296 at 10.3) |
| `piano` | 0.8 | 6.5 | +5.7 | After recovered exactly from `wet_level - level_rel` (all 81 rows); before gives 0/79 above 0.03 at 0.75–0.85 (25/79 at 0.70, 33/79 at 0.90, 35/79 at 0.95) |
| `tap` | n/a | 0.6 | n/a | After recovered exactly from `wet_level - level_rel` (2 To Rotary rows) |

The `piano` median jumped by **+5.7 dB** because the post stage plays roughly 6 dB lower than the former layer bus tap. The `fw` median dropped by **-1.3 dB** because the newly sounding pianos in mixed programs shifted the distribution.

## 2. All 29 programs: rescoring vs real delta

`sa@med_b` is the after-run score recomputed with the **before** medians (`fw = 10.1`, `piano = 0.8`).
`rescore = sa - sa@med_b`; `real = sa@med_b - sb`.
`dry_dl` and `dry_dc` are `after - before` for `dry_level` and `dry_colour` (dB).

| Program | Config | `sb` (dom) | `sa` (dom) | `ds` | `sa@med_b` | `rescore` | `real` | `dlv` | `dco` | `dry_dl` | `dry_dc` | Category |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `Bank_E__Big_Felt_Pad_Whl` | `fw` | 2.68 (level) | 8.57 (level) | +5.89 | 8.13 | +0.44 | +5.45 | +16.3 | +17.9 | +20.3 | +10.2 | Checked w/ stand-in (s4), silent in LLE both ways (-62.0 dBFS); **unexplained** |
| `Bank_C__Piano_Soft_Orch` | `fw` | 1.32 (colour) | 3.88 (colour) | +2.56 | 3.88 | +0.00 | +2.55 | +6.2 | +10.2 | +4.9 | +14.1 | Newly compared; colour-driven (`wet_colour` 5.3 to 15.5, `dry_colour` 5.3 to 19.4, `fx_colour` 4.8; same level w/ stand-in, s4) |
| `Bank_A__Classic_Wah_Clav` | `piano` | 1.77 (level) | 4.10 (colour) | +2.33 | 4.10 | +0.00 | +2.33 | +7.6 | +12.5 | +1.4 | +4.4 | Rocker filter applies (OQ95, s4) |
| `Bank_C__Vintage_Pan_Mk_I` | `piano` | 0.38 (colour) | 1.45 (colour) | +1.07 | 1.45 | +0.00 | +1.07 | +1.3 | +4.3 | +0.7 | +4.5 | Piano-only colour shift (needs live stand-in) |
| `Bank_B__Piano_Room` | `piano` | 1.07 (level) | 2.10 (level) | +1.03 | 4.00 | -1.90 | +2.93 | +8.8 | -0.4 | +9.3 | -0.5 | Former run read layer bus; same w/ stand-in (s4) |
| `Bank_B__Fan_Club_Piano` | `piano` | 1.03 (level) | 1.97 (level) | +0.94 | 3.87 | -1.90 | +2.84 | +8.5 | -1.1 | +9.2 | +0.0 | Former run read layer bus; same w/ stand-in (s4) |
| `Bank_C__Rising_Sun` | `fw` | 1.54 (width) | 2.37 (level) | +0.83 | 2.10 | +0.27 | +0.56 | +4.0 | +4.9 | +4.5 | +4.5 | Newly compared piano+synth (needs live stand-in) |
| `Bank_B__Studio_Keys_1` | `piano` | 2.15 (colour) | 2.92 (colour) | +0.77 | 2.92 | -0.00 | +0.77 | -1.0 | +3.1 | -0.6 | +2.8 | Piano-only colour shift (needs live stand-in) |
| `Bank_C__Velvet_Bop` | `piano` | 0.53 (colour) | 1.23 (level) | +0.70 | 0.97 | +0.26 | +0.44 | +2.1 | +1.8 | +3.0 | +3.2 | Piano-only colour shift (needs live stand-in) |
| `Bank_F__Pearl_Str_Fl_Whl` | `fw` | 0.65 (level) | 1.33 (level) | +0.68 | 1.77 | -0.44 | +1.12 | -7.3 | +1.2 | -5.6 | -0.1 | Mixed `fw`: `wet_level` 12.1 to 4.8 (further below both medians) |
| `Bank_E__Wah_EP_Ondre_J` | `piano` | 3.03 (level) | 3.70 (level) | +0.67 | 2.65 | +1.05 | -0.38 | +3.7 | +2.5 | +6.3 | +0.5 | Rescoring artifact (`sa@med_b` improved -0.38) |
| `Bank_B__Waits_Upright` | `piano` | 0.47 (colour) | 1.07 (colour) | +0.60 | 1.23 | -0.16 | +0.76 | +4.8 | +2.4 | +3.9 | +2.6 | Piano-only colour shift (needs live stand-in) |
| `Bank_A__J3_Open_Sky` | `fw` | 2.05 (level) | 2.62 (colour) | +0.57 | 2.62 | -0.00 | +0.58 | +4.2 | +8.4 | +3.3 | +10.7 | Newly compared piano+synth (needs live stand-in) |
| `Bank_C__Bounce_Clav` | `fw` | 1.77 (width) | 2.30 (level) | +0.53 | 2.73 | -0.43 | +0.96 | -4.2 | +1.0 | -3.5 | -3.5 | Mixed `fw`: `wet_level` 6.1 to 1.9 (further below both medians); width improved -17.7 to -9.4 |
| `Bank_B__Koln_Grand` | `piano` | 0.20 (level) | 0.72 (colour) | +0.52 | 1.47 | -0.75 | +1.27 | +5.0 | +2.2 | +6.1 | +0.6 | Piano-only level shift + small colour (needs live stand-in) |
| `Bank_E__Singing_Upright` | `fw` | 0.62 (level) | 1.13 (level) | +0.51 | 1.57 | -0.44 | +0.95 | -6.6 | +0.3 | -5.3 | -1.4 | Mixed `fw`: `wet_level` 12.0 to 5.4 (further below both medians) |
| `Bank_D__Pno_Brass_Punch` | `fw` | 0.95 (level) | 1.43 (colour) | +0.48 | 1.43 | +0.00 | +0.48 | -7.0 | +2.1 | -11.6 | +4.0 | Colour-driven (`wet_colour` 3.6 to 5.7, `dry_colour` 3.4 to 7.4; needs live stand-in) |
| `Bank_F__Chamber_Upright` | `piano` | 0.75 (colour) | 1.23 (colour) | +0.48 | 1.73 | -0.50 | +0.98 | +3.7 | +1.9 | +6.3 | +0.6 | Piano-only level shift + small colour (needs live stand-in) |
| `Bank_F__Long_EP_Ondre_J` | `piano` | 0.97 (colour) | 1.43 (colour) | +0.46 | 1.43 | +0.00 | +0.46 | +4.5 | +1.8 | +2.2 | +4.5 | Piano-only colour shift (needs live stand-in) |
| `Bank_C__Chord_N_Melody` | `fw` | 0.48 (level) | 0.93 (level) | +0.45 | 0.50 | +0.43 | +0.02 | +0.0 | +0.0 | +0.0 | +0.0 | Pure rescoring artifact (all metrics identical) |
| `Bank_D__Grand_Strings` | `fw` | 0.48 (level) | 0.93 (level) | +0.45 | 1.37 | -0.44 | +0.89 | -2.7 | +0.0 | -2.8 | +0.2 | Mixed `fw`: `wet_level` 8.7 to 6.0 (further below both medians) |
| `Bank_D__Vibra_Band` | `fw` | 0.97 (colour) | 1.40 (level) | +0.43 | 1.83 | -0.43 | +0.86 | -6.3 | +1.4 | -5.7 | +1.1 | Mixed `fw`: `wet_level` 10.9 to 4.6 (further below both medians) |
| `Bank_F__Unstable_CP` | `piano` | 1.23 (colour) | 1.65 (colour) | +0.42 | 3.47 | -1.82 | +2.24 | +7.0 | +1.7 | +6.0 | +1.0 | Piano-only level shift + small colour (needs live stand-in) |
| `Bank_A__Silver_Rush` | `fw` | 0.60 (colour) | 1.00 (level) | +0.40 | 0.72 | +0.28 | +0.12 | +2.0 | +0.5 | -3.5 | +1.9 | Mostly rescoring artifact (`rescore` +0.28 vs `real` +0.12) |
| `Bank_E__J3_White_Grand` | `piano` | 0.13 (tail) | 0.50 (colour) | +0.37 | 1.83 | -1.33 | +1.70 | +5.8 | +1.7 | +6.2 | +1.1 | Piano-only level shift + small colour (needs live stand-in) |
| `Bank_B__Velvet_Strings` | `fw` | 0.58 (level) | 0.93 (level) | +0.35 | 1.37 | -0.44 | +0.79 | -5.9 | +0.0 | -6.0 | +0.0 | Mixed `fw`: `wet_level` 11.9 to 6.0 (further below both medians) |
| `Bank_C__C_and_G` | `piano` | 0.97 (colour) | 1.27 (colour) | +0.30 | 1.27 | -0.00 | +0.30 | +3.6 | +1.2 | +4.1 | +0.6 | Piano-only level shift + small colour (needs live stand-in) |
| `Bank_D__Dyno_Chorus_Mk_I` | `piano` | 0.27 (tail) | 0.55 (colour) | +0.28 | 2.07 | -1.52 | +1.80 | +7.0 | +1.5 | +6.3 | +1.7 | Piano-only level shift + small colour (needs live stand-in) |
| `Bank_B__Live_CP_Grand` | `piano` | 1.23 (colour) | 1.50 (colour) | +0.27 | 3.13 | -1.63 | +1.90 | +7.1 | +1.1 | +5.8 | +1.1 | Piano-only level shift + small colour (needs live stand-in) |

## 3. Summary by cause

- **Pure / mostly rescoring (3):** `Chord_N_Melody` (0.0 dB change on every metric), `Wah_EP_Ondre_J` (actually improved -0.38 at the old `piano` median 0.8 because `wet_level` moved -8.3 to -4.6 dB), `Silver_Rush` (+0.28 rescore vs +0.12 real).
- **Mixed `fw` where adding the piano moved `wet_level` closer to 0 dB but further below the `fw` median (6):** `Pearl_Str_Fl_Whl` (`12.1` to `4.8`, `real` `+1.12`), `Bounce_Clav` (`6.1` to `1.9`, `real` `+0.96`; width improved `-17.7` to `-9.4`), `Singing_Upright` (`12.0` to `5.4`, `real` `+0.95`), `Grand_Strings` (`8.7` to `6.0`, `real` `+0.89`), `Vibra_Band` (`10.9` to `4.6`, `real` `+0.86`), `Velvet_Strings` (`11.9` to `6.0`, `real` `+0.79`). Because `level_rel` is measured against the `fw` median, their `real` deltas at `med_b = 10.1` are all positive (`+0.79` to `+1.12`), while the median drop from `10.1` to `8.8` actually reduced each score (`rescore` `-0.43` to `-0.44`).
- **Checked with stand-in in [lle-piano-post-stage](lle-piano-post-stage.md) s4 and explained (3):** `Piano_Room` and `Fan_Club_Piano` (former run read layer bus), `Classic_Wah_Clav` (rocker filter applies, OQ95).
- **Checked with stand-in in [lle-piano-post-stage](lle-piano-post-stage.md) s4, still unexplained (2):** `Big_Felt_Pad_Whl` (silent in LLE both ways, `-62.0` dBFS) and `Piano_Soft_Orch` (newly compared; the `+2.56` rise is driven by **dry colour**, `wet_colour` `5.3` to `15.5`, `dry_colour` `5.3` to `19.4`, `fx_colour` `4.8`, with after-run dry band gaps `dry_low -20.7`, `dry_mid -17.1`, `dry_high -22.2`; s4 only checked that the level stayed within 0.2 dB with the stand-in; the driving metric is named, the cause is not traced, see [census-gap-causes](census-gap-causes.md)).
- **Mixed `fw` colour-driven, not yet re-rendered (1):** `Pno_Brass_Punch` (`wet_level` `13.0` to `6.0`, level term `0.97` to `0.93` slightly better; the `+0.48` rise is driven by `wet_colour` `3.6` to `5.7`, `dry_colour` `3.4` to `7.4`).
- **Mixed `fw` newly compared, not yet re-rendered (2):** `Rising_Sun`, `J3_Open_Sky`.
- **Piano-only colour shift, `dry_dc` +2.6 to +4.5 dB, not yet re-rendered (5):** `Vintage_Pan_Mk_I`, `Studio_Keys_1`, `Velvet_Bop`, `Waits_Upright`, `Long_EP_Ondre_J`. Consistent with the rocker filter entering the path (ASSUMED until live stand-in rerenders confirm).
- **Piano-only level shift + small colour rise, `dry_dl` +4.1 to +6.3 dB, `dry_dc` +0.6 to +1.7 dB, not yet re-rendered (7):** `Koln_Grand`, `Chamber_Upright`, `Unstable_CP`, `J3_White_Grand`, `C_and_G`, `Dyno_Chorus_Mk_I`, `Live_CP_Grand`. Level delta matches the +5.7 dB `piano` median shift; the small colour rise pushed each score up.

## Reproduce

```bash
uv run python -c "
import csv, re
slugs = re.findall(r'\`(Bank_[A-F]__[^\`]+)\`', open('.beans/ns4-pw29--trace-the-29-piano-programs-the-post-stage-made-worse.md').read())
b = {r['slug']: r for r in csv.DictReader(open('docs/research/data/lle-fx-defaults-census.csv'))}
a = {r['slug']: r for r in csv.DictReader(open('docs/research/data/lle-piano-post-stage-census.csv'))}
sc = lambda lr, co, ta, wi: max(abs(lr)/3, abs(co)/4, abs(ta)/10, abs(wi)/10)
for s in slugs:
    x, y = b[s], a[s]
    mb = 10.1 if y['config'] == 'fw' else 0.8
    sa = float(y['score'])
    sar = sc(float(y['wet_level']) - mb, float(y['wet_colour']), float(y['wet_tail']), float(y['wet_width']))
    print(f'{s:28s} {y[\"config\"]:5s} {float(x[\"score_after\"]):4.2f} -> {sa:4.2f} @med_b={sar:4.2f}')
"
```

## 4. Live rerenders of the open programs (2026-12-31)

All 29 programs were rendered again with OS v1.66 images, the factory bank and the second piano of [lle-smp-second-piano](lle-smp-second-piano.md). Data: [lle-piano-post-stage-29-live.csv](data/lle-piano-post-stage-29-live.csv). All four runs use the same native render of 2026-12-31, so differences between them are the LLE side alone. EMPIRICAL, one run each.

| Run | LLE configuration |
|---|---|
| `T` | the run before D1768: `lle_full_census run --piano-bus-tap` (piano only: SMP layer bus; mixed: no piano, native without it) |
| `B` | post stage and firmware routing, both pianos, `kEq` filter bypassed: `NS4_LLE_IIR_ACCEL=0` and `--dsp-message 1000:1:4:W:0x3F800000` for `W` = `0x9403E`, `0x94042`, `0x94046`, `0x9404A` |
| `C` | the default oracle with layer A's piano only (the census run after D1768) |
| `A` | the default oracle, both pianos |

Scores use the medians of section 1: `T` 0.8 (`piano`) or 10.1 (`fw`), the others 6.5 or 8.8. `L` is native minus LLE wet level, `C` the wet colour gap, dB. So `T` to `B` is the signal path, `B` to `A` the `kEq` filter, `C` to `A` the second piano.

| Program | `T` | `B` | `C` | `A` | Cause |
|---|---:|---:|---:|---:|---|
| `Big_Felt_Pad_Whl` | 2.73 | 1.03 | 8.40 | 1.00 | layer B was not served: `L` 34.0 to 5.8, `C` 22.9 to 1.4 |
| `J3_Open_Sky` | 1.97 | 0.68 | 2.12 | 0.68 | layer B was not served: `C` 8.5 to 2.7 |
| `Studio_Keys_1` | 2.20 | 1.00 | 2.05 | 1.06 | layer B was not served: `C` 8.2 to 1.4 |
| `Pno_Brass_Punch` | 1.00 | 0.82 | 1.10 | 0.82 | layer B was not served: `C` 4.4 to 3.3 |
| `Dyno_Chorus_Mk_I` | 0.47 | 0.53 | | 1.52 | `kEq` filter: `C` 0.9 to 6.1 |
| `Velvet_Bop` | 0.53 | 0.50 | | 1.33 | `kEq` filter: `C` 1.4 to 3.9, `L` 8.0 to 2.5 |
| `Waits_Upright` | 0.47 | 0.57 | | 1.10 | `kEq` filter: `C` 2.0 to 4.4, `L` 8.2 to 4.2 |
| `Chamber_Upright` | 0.78 | 1.07 | | 1.25 | path (`C` 3.1 to 4.3), then `kEq` (to 5.0) |
| `Unstable_CP` | 1.23 | 1.47 | | 1.62 | colour gap already in `T` (4.9); path and `kEq` raise it to 6.5 |
| `Live_CP_Grand` | 1.25 | 1.38 | | 1.50 | colour gap already in `T` (5.0); `kEq` to 6.0 |
| `Rising_Sun` | 1.70 | 2.30 | | 2.47 | level gap already in `T` (`L` 15.2, now 16.2) against a lower `fw` median (10.1 to 8.8) |
| `C_and_G` | 1.00 | 1.93 | 1.40 | 1.93 | level term: `L` 0.7 (closer than most) against the `piano` median 6.5; colour `T` 4.0, `B` 6.6, `A` 7.7 |
| `Koln_Grand` | 0.30 | 0.60 | | 0.75 | at or under 1 in every run; rise is path and `kEq` colour (0.7 to 3.0) |
| `J3_White_Grand` | 0.31 | 0.48 | | 0.50 | at or under 1 in every run |
| `Vintage_Pan_Mk_I` | 0.63 | 0.69 | | 0.74 | no longer reproduces (1.45 in the census) with the current native core |
| `Long_EP_Ondre_J` | 0.97 | 0.72 | | 0.70 | no longer reproduces (1.43 in the census) with the current native core |
| `Piano_Soft_Orch` | 1.32 | 4.00 | | 3.88 | **not explained**, below |

`Piano_Soft_Orch` (piano and three sample layers). The sample layers are not the source: without the piano the LLE plays -62.6 dBFS, without the samples -32.5 dBFS, the full program -32.4. So the whole gap (`L` 14.4, `C` 15.5 wet) is the piano voice. `kEq` is not the cause (`B` `C` 16.0). Dry, held 16,384 samples from 2,000 after onset, note 60: both sides peak at 262 Hz, but the second harmonic is 21 dB under the fundamental in the LLE and 7 dB under it natively, and the LLE keeps harmonics at 1.6 to 2.1 kHz that the native render lacks. The ARM names strokes 464 and 455 at note on. Which strokes and filter the native core uses here was not compared. `T` did not include the piano (mixed program), so the gap is newly measured, not new.

The verdicts "`kEq` filter" rest on `B` against `A`, which also differ by the gate words written at tick 1,000. Which row the instrument's filter plays stays open (OQ95).

## Implications

Before section 4:

- **12** of the 29 programs are explained: median rescoring (3), mixed `fw` whose `wet_level` moved closer to 0 dB but further below both `fw` medians (6), and explained stand-in rerenders already in [lle-piano-post-stage](lle-piano-post-stage.md) s4 (3).
- After section 4, **28** have a cause or no longer exceed the limit and 1 (`Piano_Soft_Orch`) is open.
- Before section 4, **17** of the 29 programs remained open: `Big_Felt_Pad_Whl` (silent in LLE both ways) and `Piano_Soft_Orch` (colour), both still unexplained, plus **15** not yet re-rendered with a live LLE stand-in (`Pno_Brass_Punch`, 2 mixed `fw`, 5 piano-only colour, and 7 piano-only level). `12 + 17 = 29`.

## Follow-ups

- Compare the native core's strokes and timbre for `Piano_Soft_Orch` with the LLE's strokes 464 and 455.
