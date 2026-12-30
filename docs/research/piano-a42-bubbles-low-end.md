# `Bubbles Mk I` (A:42): the missing low end is the Wah LFO, in the LLE too

- **Checked:** 2026-12-30 (`main` `9e0a52b6`)
- **Sources (local, never committed):** factory bank v1.66, OS v1.66 (ARM and SHARC images, `NS4_WAVE_TABLES`), `lle_engine_run` through the firmware routing with the census options (`tools/lle_full_census.py`), `lle_census_native`.
- **Question:** owner report: the lowest keys of A:42 seem to lack bass next to a video of the instrument (YouTube `_zksT69H30c` at 4:28; the video was not downloaded or compared).

## 1. The program

`Program/Bank A/Bubbles Mk I.ns4p` (bank slot 25 from 0, so A:42). Piano layer A only (Electric, Timbre Off, Touch Light, Pedal Noise on), no split, no Amp/EQ, no compressor, no organ or synth. Effects: Mod 1 = Wah LFO (type 8, amount 1.0, rate 1.0, no morph) and Reverb Spring 0.10.

## 2. App against the LLE, one stage off at a time

Notes 28, 33, 36, 40, 45, 52, 60, velocity 80, 1 s held. One host scale for all runs: the median broadband gap with both effects off. EMPIRICAL (one run each).

| Variant | App minus LLE |
|---|---|
| Both effects off | within 0.1 dB in total and in every band up to 500 Hz, every note |
| Reverb off only | the same as the full program |
| Wah off only | within 0.2 dB in total |
| Full program | total -0.9 to -1.5 dB up to note 45, -2.8 and -2.3 at notes 52 and 60; 25 to 250 Hz bands -0.8 to -1.0 dB |

The source, level, Timbre and reverb are not the cause.

## 3. What the Wah takes

Full program minus both effects off, dB:

| Note | 25 to 250 Hz, LLE | 25 to 250 Hz, app | Total, LLE | Total, app |
|---:|---:|---:|---:|---:|
| 28 | -22.1 | -23.0 | -21.7 | -22.6 |
| 33 | -18.3 | -19.3 | -17.4 | -18.4 |
| 36 | -16.9 | -17.7 | -15.5 | -16.5 |
| 40 | -19.1 | -19.9 | -16.9 | -18.0 |
| 45 | -17.1 | -18.0 | -5.6 | -7.2 |
| 52 | -14.3 | -15.4 | -1.7 | -4.6 |
| 60 | 4.8 | 2.2 | -0.8 | -3.2 |

The thin low end is the program's Wah: the firmware, run in the LLE, takes within about 1 dB of what the app takes.

## 4. Piano opt-ins at the low notes

`ns4 render-patch` of the full program, notes 28, 33, 40, against the default, 25 to 250 Hz: `--firmware-piano-timbre`, `-chain`, `-bus`, `-release-time`, `--piano-slew-fw`, `--firmware-piano-deemphasis` change nothing there; `--piano-smp-ring` -0.5 dB. The opt-outs `--legacy-piano-fx1` and `--legacy-piano-level` are louder, but with both effects off the default already equals the LLE. Without `NS4_WAVE_TABLES` the render is the same.

## Implications

- No bug found and no sound changed.
- The extra 1 dB (up to 3 dB at notes 52 and 60) of the app's Wah is not attributed; the LFO Wah call rate (OQ38, [wah-colour-gap](wah-colour-gap.md)) is one candidate and was not tested here.
- If the instrument has more low end than this, it differs from what the LLE plays, or it was not playing the stored program (Mod 1 off or edited). Neither can be told from here.

## Follow-ups

1. The owner's OK to compare the video, or better a dry recording of A:42 at notes 28 and 40 with Mod 1 on and off.

## Reproduce

```bash
export NS4_WAVE_TABLES="<OS v1.66 update .exe>"
echo 'Program/Bank A/Bubbles Mk I.ns4p' > one.txt
# per note and variant (--ablate mod1 | reverb | mod1,reverb), its own work directory W
lle_census_native BK.ns4b W --only-file one.txt --ticks 27000 --no-dry \
    --event 1500:on:28:80 --event 25500:off:28 [--ablate mod1]
# then tools/lle_full_census.py run_oracle(..., "wet", script=<the same events>) on W
```

The band levels were computed by a one-off script over those renders.
