# Organ release: what holds the sound after note off

- **Checked:** 2026-12-24, `main` at `5634a758`, OS v1.66, release build, `NS4_LLE_FIR_ACCEL=1`.
- **Sources:** the factory bank's 23 organ-only programs of the census ([native-vs-lle-full-sound](native-vs-lle-full-sound.md)), dry renders, note 60 at velocity 100, note off at ARM tick 9500; the LLE as oracle; native renders from `lle_census_native`.
- **Question:** why does the LLE organ keep sounding after note off when the native one stops (bean `ns4-fso1`)?

## Answer

The default native organ has no delay memory after its key weights. Two firmware DSP stages have it, and both are already ported as opt-ins:

| Stage | Switch | What it holds |
|---|---|---|
| Leslie (PNO core 1) | `--leslie firmware`, with `NS4_LESLIE_TAIL` for its cabinet tables ([leslie-cab-tables](leslie-cab-tables.md)) | the first 35 ms; the native port alone is silent after that |
| B3 organ processor `0x121E2B` | `--b3-processor on` | the level from about 35 to 100 ms |
| Farfisa organ processor `0x122B85` | `--tone-source farfisawheels --farfisa-processor on` | the same for the Farfisa model |

No release constant was added or fitted.

## Census tail gap (native minus oracle, 23 programs)

Census tail: level from 20 ms after note off to the end, relative to the held level, floor -80 dB.

| Native render | Median gap dB | Programs within 10 dB |
|---|---:|---:|
| default | -27.0 | 7 |
| `--b3-processor on` | -3.2 | 18 |
| `--leslie firmware` | -1.7 | 21 |
| both | +0.0 | 21 |

The median of one number hides the shape: `--leslie firmware` alone is within 2 dB of it and still silent from 35 ms on. Both switches are needed for the decay. Without `NS4_LESLIE_TAIL` the last two rows are +0.0 (21) and +2.0 (18).

## Level after note off, 5 ms windows, dB under the held level

`B3 70s Rock` (rotary on):

| ms after note off | 0 | 5 | 10 | 15 | 20 | 25 | 30 | 35 | 40 | 45 | 50 | 60 | 70 | 80 | 90 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| oracle | -2 | -5 | -11 | -16 | -27 | -36 | -38 | -46 | -48 | -51 | -58 | -63 | -75 | -85 | -90 |
| default | -2 | -14 | -30 | -48 | -69 | -86 | -99 | -99 | -99 | -99 | -99 | -99 | -99 | -99 | -99 |
| `--leslie firmware` | +1 | -5 | -10 | -19 | -29 | -45 | -45 | -99 | -99 | -99 | -99 | -99 | -99 | -99 | -99 |
| `--b3-processor on` | -1 | -15 | -23 | -37 | -33 | -38 | -53 | -49 | -57 | -63 | -62 | -80 | -93 | -92 | -99 |
| both | 0 | -3 | -11 | -17 | -28 | -44 | -42 | -48 | -54 | -55 | -60 | -68 | -81 | -87 | -95 |

`B3 Reggae` and `B3 Shade` have the same shape. With the oracle's rotary switched off (same programs), its level drops by more than 20 dB within 10 ms, like the native render without the Leslie; that places the first part of the hold in the Leslie.

## Not closed

| Program | Observation |
|---|---|
| Farfisa II | with the Farfisa switches, census tail -48 dB against the oracle's -55 |
| Tiny Transistor (Farfisa, no rotary) | with the Farfisa switches, -49 dB against -66: native holds longer. Not attributed |
| Vox programs | silent in both after note off |

`--b3-voice-alloc` (the ARM's release voices, a separate PR) moves single windows of the three B3 programs by a few dB and does not set the length.

## Commands

`organ.txt` lists the archive entries of the census programs whose `engines` column is `organ`; `LLE` is the oracle image directory ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 7); `BANK` is the factory `.ns4b`; `OSFILE` is the v1.66 update file.

```bash
export NS4_WAVE_TABLES=OSFILE NS4_LESLIE_TAIL=OSFILE
python tools/lle_full_census.py run --work W --lle-dir LLE --backup BANK --only-file organ.txt
cargo run --release -p nord-tools --bin lle_census_native -- BANK P --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 --only-file organ.txt --b3-processor on
python tools/lle_release_env.py W default=W processor=P
```

The other rows are further `lle_census_native` runs with the switch of the row. The pinned behaviour is `crates/nord-core/tests/organ_release_tail.rs`.

## Implications

- The "Release" row of the census is a default-options gap, not a missing mechanism. Turning on the two switches is what closes it.
- The B3 processor stage is costly and offline in places ([organ-b3-tail](organ-b3-tail.md)); a default flip is a separate decision.

## Follow-ups

- Tiny Transistor: find what ends the Farfisa sound sooner on the oracle.
