# Synth stereo path: where the width of the Grand Pad synth layer comes from

- Checked date: 2026-12-23, OS v1.66.
- Sources (local, never committed): factory bank (`Program/Bank A/Grand Pad.ns4p`), OS 1.66 images and update file, `tools/lle_full_census.py`, `lle_census_native`, `ns4 render-patch`, the committed stream [data/piano_events__zksT69H30c.json](data/piano_events__zksT69H30c.json).
- Question: OQ21b. Which synth stereo path words does the emulator miss?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Short answer

| Item | Finding | Tag |
|---|---|---|
| Source of the width | The unison lanes of the stage wave. Grand Pad layer A is SUPER 0 at Unison 3; the firmware stage writes lane x and lane y ([synth-stage-unison](synth-stage-unison.md)) | VERIFIED (words and stage model), EMPIRICAL (width below) |
| Port | Already in the engine, opt-in `--synth-stage-unison`. Nothing new was ported | |
| Effects | The LLE is as wide with every effect off as with them on (-7.2 against -6.9 dB), so no amp or reverb stage makes the width here | EMPIRICAL (run) |
| `0xC02BB10C`, `0xC02BB2C4` | Named in the question as amp pan words. They are the module entries of the FX routines `RM` and `PHAS 1` ([fx-mod-types](fx-mod-types.md), [fx-mod2-types](fx-mod2-types.md)); [fx-contexts](fx-contexts.md) lists them in FX unit contexts. Neither is a synth voice stage | VERIFIED (by those notes) |
| Layer pan | The program stores one per layer and the firmware applies it ([synth-layer-pan](synth-layer-pan.md); corrects the earlier row). Grand Pad's is 0 | VERIFIED there |

## 2. Synth alone, LLE against native

Held C4, velocity 100. Width is side over mid in dB (`lle_census_audio.measure`; -30 is mono). The LLE routing carries no piano, so the native side is the render without piano (`*-np.wav`). EMPIRICAL, one run each.

| Render | Effects off | Effects on |
|---|---:|---:|
| LLE | -7.2 | -6.9 |
| Native default | -30.0 | -28.0 |
| Native `--synth-stage-unison`, start phases from the OS file (`NS4_WAVE_TABLES`) | -4.5 | -4.8 |
| Native `--synth-stage-unison`, ASSUMED start phases | -1.2 | -1.3 |

The default is mono where the firmware is not. The switch comes within 2.7 dB with the OS file. The rest is consistent with the phase and channel allocation gaps of [synth-stage-unison](synth-stage-unison.md) "Not covered" (ASSUMED, not isolated).

```bash
echo "Program/Bank A/Grand Pad.ns4p" > W/only.txt
uv run python tools/lle_full_census.py run --work W/lle --lle-dir DIR --backup BK.ns4b --only-file W/only.txt
NS4_WAVE_TABLES=<OS 1.66 update .exe> target/release/lle_census_native BK.ns4b W/stage --only-file W/only.txt \
  --event 1500:on:60:100 --event 9500:off:60 --ticks 14000 --synth-stage-unison
# width of W/lle/{lle,native}/*.wav and W/stage/native/*.wav
uv run python -c "import sys; sys.path.insert(0,'tools'); import lle_census_audio as a; print(a.measure(a.read_wav(sys.argv[1]))['width'])" FILE.wav
```

## 3. The full program against the recorded hardware width

Segment `pianopad_grand` replayed with the transcribed notes, velocities and pedal, `NS4_WAVE_TABLES` set, width as the side / mid RMS ratio of `tools/video_ref.py` over the 30 s. The hardware value, 0.54, is the one of [grand-pad-leftovers](grand-pad-leftovers.md); the video was not measured again. EMPIRICAL.

| Flags (`ns4 render-patch ... --events`) | Width |
|---|---:|
| default | 0.524 |
| `--synth-stage-unison` | 0.600 |
| `--synth-sustain-pedal` | 0.475 |
| `--synth-stage-unison --synth-sustain-pedal` | 0.624 |
| Hardware | 0.54 |

The events come from `emu_events.segment_stream('transkun', spec['video'], segment, out)` on [data/emu_vs_hw_segments.json](data/emu_vs_hw_segments.json).

The default already sits 0.02 under the hardware, although its synth layer is mono: the piano supplies the width. The switch is closer to the firmware for the synth layer and further from this one clip for the mix. No default changes (D22).

## Implications

- OQ21b has no missing stereo stage for this program. What is left is the default flip of `--synth-stage-unison`, the start phases, and the tail length (not examined here).

## Follow-ups

- Run the clip guard with `--synth-stage-unison` where the videos are available.
- Trace the synth layer gain and piano level of this program against the LLE before reading the mix width as evidence either way.
