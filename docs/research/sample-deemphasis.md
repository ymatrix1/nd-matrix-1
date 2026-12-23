# Sample dry colour: an oracle artefact and the SY tail filter

- **Checked:** 2026-12-23, `main` at `a21aee5f` (the branch base), OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images, `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (195 `.nsmp4`), `lle_engine_run --fx-routing firmware`, `tools/lle_full_census.py`, capstone listing of `bank0_CODE.bin`. Data (numbers and program names): [sample-deemphasis.csv](data/sample-deemphasis.csv).
- **Question:** why do the SAMPLE programs differ from the LLE in dry colour (median above the 4 dB limit, native "darker" above 9 kHz)?

## 1. The oracle played every synth voice in blocks with half of the samples missing

| Finding | Evidence | Tag |
|---|---|---|
| Strong oracle partials above 7 kHz sit at `10,850.6 Hz +- f` and `21,701 Hz - f`, `-23..-38 dB`, on sample programs and on pure synth programs (`Synth Clarinet`: 9,542 = 10,851 - 1,308) | spectrum of the census renders | EMPIRICAL |
| Each tone pass writes 4 new samples per voice bus; two tone passes run per FX pass of 4 frames; the FX copy took the newest pass only | dump of the PNO core 2 transmit half, 12,659 tone passes against 6,330 FX passes | EMPIRICAL |
| The samples of consecutive passes are one continuous stream at `2 F = 86,805 Hz`: read so, nothing above `-90 dB` past 7 kHz. Taking the newest block only gives `-30 dB` images | same dump, FFT of the whole stream, of every second sample and of the newest blocks | EMPIRICAL |
| Fix: the voice buses (words 0..23 of each FX core half) take every second sample of both passes (`nord_lle::fw_route::voice`). `Synth Clarinet` host: nothing left above 7 kHz, RMS 0.02596 against 0.02597, same partials | `lle_engine_run` before and after; `cargo test -p nord-lle --lib fw_route` | EMPIRICAL |
| Which filter the hardware uses for the 2:1 step is not identified. With no energy near 21.7 kHz the choice does not move the audible band | | ASSUMED |
| The organ words (`+0x18` on, 4 words per pass, ping-pong halves) are **not** changed. They also lose one pass in two, in another layout | B3 Reggae dump | EMPIRICAL, open |

The harness follows the half of the voice words on its own, because the organ words ping-pong while the voice words stay in one half.

This removes the "9 to 18 kHz on the firmware routing" limit of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s3 for synth and sample. Its synth and sample tables were measured before the fix.

## 2. The SY unpacker runs a per-stroke 1-pole filter

`y[n] = -c1 x[n] + c0 y[n-1]` on each decoded frame, at the stroke's sample rate.

| `\0stk` byte `+0x37` | `c0` | `c1` | Strokes in the factory bank |
|---:|---|---|---:|
| 0 | 0 | -1 (pass through) | 1,304 |
| 1 | `0x3F2F8A09` (0.6857) | `0xBEA0EBEE` (-0.3143) | 430 |
| 2 | `0x3F128F5C` (0.5725) | `0xBEDAE148` (-0.4275) | 5,684 |

| Finding | Evidence | Tag |
|---|---|---|
| The ARM compares the stroke field with 1, 2 and 0 and loads the pair from the literal pool `0xC01E23B8..0xC01E23C8` into voice words `+0x40 / +0x44` | listing `0xC01E0D38..0xC01E0D50`, `0xC01E2234..0xC01E226C` | VERIFIED |
| The field is byte `+0x37` of the `\0stk` payload: it agrees with the `DM(0x92420 / 0x92421)` messages on 194 of 194 multisamples (the 195th has no zone for note 60, so the oracle cannot play it); no other byte in the first 200 of any chunk every file holds (first `stk` only) does with at most 8 values | `tools/nsmp4_tail_census.py check` (section 4) | VERIFIED (run) |
| All strokes of an instrument hold the same value; no stroke holds a value other than 0, 1, 2 | `tools/nsmp4_tail_census.py scan` (section 4): 195 instruments, 7,418 strokes, 0 mixed | VERIFIED (data) |
| The SY unpacker applies exactly this recurrence | [sy-pitch-entry-writer](sy-pitch-entry-writer.md) s8, `the_unpacker_decodes_the_chain_stream_to_the_note` | VERIFIED |
| `lle_engine_run --sample` fed every sample with the pair of selector 2; it now takes the pair of the stroke | `nord_lle::sample_pcm::stroke_tail` | |

The native engine had no such stage. It is ported as the opt-in `--sample-deemphasis` (D1317).

## 3. Measurement

34 sample-only programs at octave 0 that both sides render, note 60, effects off. Medians of native minus oracle, dB. "Own sample" are the 18 programs whose single bound sample is the one they play; the other 16 need samples the harness cannot bind and mostly measure that.

| Set | Run | colour | colour below 9 kHz | high 2.25..9 kHz | air 9..18 kHz | over 4 dB | colour, effects on |
|---|---|---:|---:|---:|---:|---:|---:|
| own sample (18) | before | 5.45 | 2.80 | +1.75 | -22.0 | 14 | 5.40 |
| | oracle fixed | 2.30 | 2.25 | +4.10 | +3.0 | 5 | 3.55 |
| | + `--sample-deemphasis` | 1.75 | 0.95 | +1.75 | 0.0 | 1 | 2.10 |
| all (34) | before | 7.70 | 3.50 | -1.45 | -24.0 | 30 | 8.05 |
| | oracle fixed | 4.80 | 3.30 | +1.75 | 0.0 | 18 | 6.25 |
| | + `--sample-deemphasis` | 2.15 | 2.00 | +0.20 | 0.0 | 15 | 4.50 |

The default native render is byte identical to the branch base on the 70 census WAVs. The flag changes 50 of them.

## 4. Reproduce

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file sample.txt
uv run python tools/lle_census_metrics.py measure --work W --out fix.csv
# native with the flag: the same census command with --sample-deemphasis into a second work dir,
# then copy W/lle into it and measure
target/release/lle_census_native BK.ns4b W2 --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 --only-file sample.txt --sample-deemphasis
# section 2: the strokes, then the ARM messages (195 oracle runs of 1,800 ticks)
uv run python tools/nsmp4_tail_census.py scan --backup BK.ns4b
# {'instruments': 195, 'strokes': {0: 1304, 1: 430, 2: 5684}, 'mixed': 0}
uv run python tools/nsmp4_tail_census.py check --backup BK.ns4b --lle-dir DIR --program "Acoustic Guitar.ns4p" --work W3
# multisamples 195, with a pair sent 194, agree with +0x37 194, no zone for the note 1, failed 0
# bytes that determine the pair: [('stk', 55)]
```

`DIR` as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6. `sample.txt` holds the backup entry names of the `engines = sample`, no `sample_octave` rows of its CSV.

## Implications

- The "native darker above 9 kHz" reading came from the harness. It is not an engine fault.
- With a right oracle the engine is brighter than the firmware on samples of selectors 1 and 2 (82 % of the factory strokes), by the missing filter.
- The default flip needs the D22 clip guard (17 clips), which is not in a cloud session.

## Follow-ups

- Rerun the synth tables of the full-sound census with the fixed routing.
- Organ words of the strip: two passes of 2 frames per FX pass, only one copied.
- Own-sample programs still over 2 dB after the port: `Dynamic Trumpet` (native darker above 2.25 kHz), `Stereo AnaStr II` (selector 0, native 17 dB under above 2.25 kHz). Not attributed.
