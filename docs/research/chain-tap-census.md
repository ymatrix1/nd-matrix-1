# Chain tap census of the 384 programs, rerun on current main (2026-12-23)

- **Checked:** 2026-12-23
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, OS v1.66 `target/fw_unpacked`, `target/PNO/core{1,2}_sram.bin`, `target/oracle/{sy,smp}.bin`; `tools/program_rank_chain.py` (live ARM + SHARC, key 60 velocity 100, `--smp`, `--expect`, `--audio-for` the SAMPLE programs; the SY chip now runs with the `slots` tap), `tools/program_expect.py`, `ns4 render-patch ENTRY --note 60 --velocity 100 --frames 24000 --hold 12000` (checkout defaults; native renders from `main` at `501309a8`, with the Ladder24 filter envelope default of D1302), `tools/census_tap_gap.py`. Data: [chain-tap-census.csv](data/chain-tap-census.csv) (numbers only). Previous run: 2026-12-07.
- **Question:** ([audio-remaining](audio-remaining.md) row 24) which of the 384 programs are silent, clipped or far from the LLE under the `tools/compare_core_lle.py` convention (mono, held window 0.0875 to 0.2375 s, DAC = host x + 6.02 dB), and what are the top causes?

What each program still uses that is assumed or unmodelled is a separate, static count: [feature-gap-census](feature-gap-census.md).

Tags: **EMPIRICAL** (one run, one note, harness numbers).

## 1. Short answer

| Result | 2026-12-23 | 2026-12-07 |
|---|---|---|
| Programs with a native render and a chain record | 384 of 384 (0 failed harness runs) | 384 of 384 |
| Native silent at key 60 (0.25 s hold) | 1: Bank F/5th Poly Arp (arp, first step after the hold) | 1 |
| Native clipped (peak >= 0.99) | 0 (peak -59.6 to -5.5 dBFS, median -18.4) | 0 (-56.4 to -3.3, median -16.5) |
| Chain tap silent although `program_expect.py` marks the engine audible | 1: Unclocked Pad (SY) | 7 |
| No tap at all for an audible engine | 0 | 0 |
| Chain clipped (PNO core 1 lane word >= 0.5) | 0 of 25 programs whose selected tap is PNO core 1 | 0 of 26 |
| "Far" (more than 6 dB from the median offset of its tap kind) | 152 of 384, **mostly the tap's own scale** (s2) | 137 |

**The census still cannot give a level verdict for 5 of the 6 tap kinds.** Gap = tap peak (DAC terms) minus the native peak inside the held window.

## 2. Per tap kind

| Tap | Programs | Median gap dB | Range dB | Corr with native held peak | Reading |
|---|---|---|---|---|---|
| PNO core 1 lane (organ) | 25 | +3.4 | -4.7 .. +10.1 | 0.76 | host-scale word, the only tap with a usable level |
| SMP ring (piano layer A) | 97 | -4.5 | -16.3 .. +10.0 | 0.42 | layer A before the chain; no program level |
| SY ring (SAMPLE, three voice slots) | 102 | +5.9 | -5.7 .. +32.7 | 0.02 | stand-in sample; 67 read exactly 1, 2 or 3 times one value |
| PNO core 2 voice window (synth) | 160 (159 with a gap) | +16.2 | -6.2 .. +47.2 | 0.16 | voice record before layer gain and FX |

## 3. Top 10 causes

Counts overlap. The CSV is ranked: hard flags first, then by absolute residual after removing the median of the tap kind.

| # | Cause | Programs | Example (numbers) | Kind |
|---|---|---|---|---|
| 1 | **PNO core 2 window is the voice record before layer gain and FX** | 159 synth taps | Glow Chords Whl tap -14.1, native held -61.3; ScissorSplit Whl -7.5 / -53.4 | tap |
| 2 | **SY ring carries no per-program level**: the harness binds one stand-in sample to every sample layer ([program-ranking](program-ranking.md), [sample-sy-slots](sample-sy-slots.md) s3) | 102 SY taps | -19.3 dBFS in 37, -13.3 (two voices) in 16, -9.8 (three) in 14. The 2026-12-07 text called this saturation; it is the stand-in | tap |
| 3 | **SMP tap (layer A, no program level) against native with the program level** | 97 | J3 Electric Pno -16.5 / -26.5 (residual +14.5); Dyno Stone Mk I -23.7 / -7.5 (-11.8) | tap / native level |
| 4 | **A program with a piano layer and another engine is ranked by the other engine's tap** | 55 | Cinematic Grand residual -22.4 (tap -16.2, native -10.0); Marimba Pad Whl -20.3 | tap |
| 5 | **Two-layer piano programs: layer B has no tap of its own** (D216, D235; measured on the layer buses since, no layer B difference: [piano-layer-b-bus](piano-layer-b-bus.md)) | 33 | Simple Tune: layer A silent on the SMP tap, ranked through the PNO 2 window | coverage |
| 6 | **Arp programs: the chain holds 15,000 ticks, the native render 0.25 s** | 31 arp programs; native silent 1 | 5th Poly Arp: native -240 dBFS; ZigZag Arp J3 native held -45.7 | native harness |
| 7 | **Native very quiet** (whole-render peak below -35 dBFS, the silent arp included) | 19 (10 below -40) | Glow Chords Whl -59.6, ScissorSplit Whl -53.0, J3 80 Underscore -48.8 | native, unverified (gain staging, closed filter, arp) |
| 8 | **Organ lane more than 6 dB from the median** (organ level `K`, [audio-remaining](audio-remaining.md) row 3) | 5 of 25 PNO 1 taps | Ready ta Scream -8.2, B3 Shade -7.7, Cathedral Pipes +6.7 (residuals) | native or LLE (open) |
| 9 | **Pre-filter stage record of the wavetable readers above unity** (answered, [wavetable-window-scale](wavetable-window-scale.md): SUPER carries a DC term, WAVETABLE a larger word scale and an onset spike; not a program level) | 10 (+8.1 to +14.9 dBFS) | Dance Lead, Gravity Whl +14.9 | tap |
| 10 | **SY ring still silent: no voice starts** (arp on the sample layer at 16 bpm, past the hold) | 1 | Unclocked Pad | harness hold (bean `ns4-9qat`) |

Causes 1 to 5 and 9 are about the measuring point, not the engines: no program can be called wrong by them.

## 4. What changed since 2026-12-07

| Change | Effect | Tag |
|---|---|---|
| **Tool fix:** `program_rank_chain.py` starts the SY chip with `=slots`, so the tap sums all three voice slot pairs of the SY frame (before: words 0 and 1 only; [sample-sy-slots](sample-sy-slots.md), D1106) | silent SY ring 7 to 1: Oo Pad Whl, Hangar Choir, Pillow Fight, Helium Whl, Bell Strings, Glass Pad now read. 12 programs now select the SY tap (11 from SMP, 1 from PNO 1); SY taps 90 to 102. It is a presence tap, not a level | EMPIRICAL |
| Tap levels for programs whose selected tap is PNO 1, PNO 2 or SMP in both runs | unchanged within 0.1 dB | EMPIRICAL |
| Native defaults (level and default changes on `main` between the runs, not attributed one by one) | held-window peak differs by more than 0.5 dB in 238 programs; median whole-render peak -16.5 to -18.4 dBFS; "far" 137 to 152 | EMPIRICAL |
| `sharc-live` rebuilt on current `main` after the run (the full run used the build of the session's start) | 34 programs rerun, tap levels identical (largest difference 0.0 dB) | EMPIRICAL |

## 5. What this does not claim

One note (60), velocity 100, one run per program. The native side is the checkout defaults with no firmware flags (the product path, not `--firmware-all`). "Far" uses a convention (6 dB, ASSUMED). No hardware recording.

## Implications and follow-ups

The layer bus census and a cause per program are in [host-scale-taps](host-scale-taps.md) sections 5 and 6 (2026-12-26). The causes and their briefs are unchanged in kind: [chain-tap-census-followups](chain-tap-census-followups.md). Causes 6 (arp hold) and 7 (quiet native programs) are answered there. Still open: host-scale taps (bean `ns4-7d2q`; causes 1 to 5), the consumer of SY frame words 2 to 5 (bean `ns4-n14d`) and Unclocked Pad with a long hold (bean `ns4-9qat`).

## Reproduce

```bash
python tools/program_expect.py --programs factory_programs/Program --ns4 ns4 --key 60 --out expect.jsonl
# native renders: ns4 render-patch "<entry>" --backup <ns4b> --note 60 --velocity 100 --frames 24000 --hold 12000 --wav wav/<Bank>__<Name>.wav   # spaces in the bank and the name become underscores: Bank_A__12dB_Sweep.wav
# chain: tools/program_rank_chain.py as in program-ranking.md (Reproduce), plus --smp, --expect, --audio-for
python tools/census_tap_gap.py --chain chain/chain.jsonl --expect expect.jsonl --wav-dir wav --csv docs/research/data/chain-tap-census.csv
```
