# The level of a sample note: map gains, not the stroke gain

- Checked date: 2026-12-30, OS v1.66.
- Sources (local, never committed): OS 1.66 images, factory bank, `tools/sample_map_gain_check.py`, `tools/lle_full_census.py`, `lle_census_native`. Committed: [data/sample-map-gain-census.csv](data/sample-map-gain-census.csv).
- Question: why do the sample layers of a program mix at other levels than on the LLE (bean `ns4-slvl`)?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Result

| Item | Finding | Tag |
|---|---|---|
| Header gain (`\0map` 0..3) and key gain (`6 + 10 k`, 24 bit, unity `0x100000`) | Lowering either by 12 dB lowers the LLE output by 12.00 dB | VERIFIED (run, s2) |
| Key | The sounding key: a layer one octave up reads record 72 for a struck 60 | VERIFIED (run, one program) |
| Stroke gain (`\0stk +0x39`, dB) | Changing it by -12 dB or to 0 leaves the output unchanged; the ARM stroke reader also stops before `+0x39` ([cbin-and-presets](../specs/cbin-and-presets.md)) | VERIFIED (run, s2) |
| Engine default | Applies the stroke gain and ignores the map gains | VERIFIED (code) |
| Port | `--sample-map-gain`, opt-in | |
| Absolute level | With the port, sample programs sit about 6 dB above the LLE | EMPIRICAL (s3), cause open |

## 2. Reproduce

`PROGRAM.ns4p` plays one sample layer (the other layers at level 0, `ns4 convert`).

```bash
cargo build --release -p nord-tools --bin lle_engine_run
uv run --with numpy --with scipy python tools/sample_map_gain_check.py PROGRAM.ns4p SAMPLE.nsmp4 --lle-dir DIR --work W [--layer c] [--key 72]
```

Two factory layers of `Cute Orchestra` (`Metallophone`, key 72; `SymphStr Pizz`, layer C, key 60): header and key each move the level by exactly -12.00 dB, the stroke gain by 0.00 dB. A third (`SwingStr Legato`, layer B) gave the same for the key and stroke gains.

## 3. The 113 factory programs with a sample

One note, effects off, native minus LLE level in dB; the same LLE renders for both columns. The reference is the synth-only programs of [native-vs-lle-full-sound](native-vs-lle-full-sound.md), median 9.1 dB. `EMPIRICAL` (one run).

| Set | Programs | Median, stroke gain (default) | Median, map gains |
|---|---:|---:|---:|
| All | 113 | 8.8 | 13.6 |
| Sample layers only | 57 | 8.9 | 15.0 |
| Synth and sample | 23 | 12.1 | 15.9 |

So the default agrees with the synths on average, by a coincidence of two errors: the map header gain (1 to 9 dB, typically 6) is missing and so is an attenuation of about the same size. The map law alone does not close the gap, and the spread of the sample-only programs does not shrink (standard deviation 2.9 before, 3.2 after). No stored field tried explains the rest: the section gains `0x517`, `0x51A`, `0x51D`, `0x520` (-6 dB in every factory file) do not move the LLE level outside Unison.

## Implications

- The port stays opt-in ([D2099](../decisions/D2099-sample-map-gain-opt-in.md)): many programs get further from the LLE with it.
- The stroke gain must not be read as a playback gain.

## Follow-ups

- Find the sample path's fixed attenuation and the per-program remainder (bean `ns4-slvl`).
- Sample velocity: native and LLE agree from 127 to 100 and part below (by 4 to 12 dB at velocity 64 to 30 on two layers), a separate gap.
- A layer one octave up reads the gain of key 72; the engine still picks its zone by the struck key.
