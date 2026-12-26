# Piano and organ level (D1486): before and after renders

- **Checked:** 2026-12-25, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 OS update file.
- **Question:** how much quieter are the renders with the D1486 set on?

Notes 48, 64, 67, 72, velocity 90, 4 s, released at 3 s. RMS of the whole render (EMPIRICAL, one run). "Before" is the same build with the four opt-outs. These are not comparisons with a recording.

| Program (bank/name) | Before | After | Change |
|---|---:|---:|---:|
| A/Astoria Grand | -24.3 dB | -31.7 dB | -7.4 dB |
| A/Classic Wurly | -18.3 dB | -26.2 dB | -7.9 dB |
| A/B3 Chords n Solo | -20.2 dB | -27.3 dB | -7.1 dB |
| A/Vintage Vox J3 | -25.0 dB | -31.6 dB | -6.7 dB |
| A/Space Drama II | -27.9 dB | -30.7 dB | -2.8 dB |
| A/NS4 Palette | -23.2 dB | -29.2 dB | -6.0 dB |

```bash
ns4 backup BK.ns4b --extract "Program/Bank A/Astoria Grand.ns4p" p.ns4p
ns4 render-patch p.ns4p --backup BK.ns4b --program-file p.ns4p --notes 48,64,67,72 \
  --velocity 90 --frames 192000 --hold 144000 --wav after.wav
# before: add --legacy-piano-fx1 --legacy-organ-level --legacy-pipe-velocity --legacy-b3-chain-swell
```

## Implications

- The set only lowers these six; the bank wide counts are in D1486.
- The owner was told 4.5 to 7.4 dB quieter; these six read 2.8 to 7.9 dB.

## Follow-ups

- Compare with a recording once the organ level gap (OQ24) has one.
