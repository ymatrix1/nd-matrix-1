# The RevJ v1.46 factory set against the Muziekbundel video (OQ56, OQ21b)

- **Checked:** 2026-12-24, OS v1.66 engine and LLE, built from `main` at `e2dde56d2` (later commits, D1482 among them, not re-run, except the A:41 rows of s3 and s4: rebuilt on `1bb13a841`, where the A:45 Muziekbundel renders are byte identical to the first build).
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevJ v1.46.ns4b` from [assets.nordkeyboards.com](https://assets.nordkeyboards.com/media/documents/JhgKNoap/Nord%20Stage%204%20Factory%20Restore%20RevJ%20v1.46.ns4b) (3,141,824,534 bytes, SHA-256 `55bc936ea17696306fe6bec805d2e6473f0a0a79689a6b3b7c283a9abaab09be`); the RevK v1.66 restore; the OS 1.66 update file (`NS4_WAVE_TABLES`) and LLE images. The videos and their audio were not downloaded and are not present, so every hardware number here is one already recorded: the program maps ([Muziekbundel](data/video_z0uqu_programs.json), [Part A](data/video_part_a_programs.json)), the Transkun streams, the per second level of Part A ([piano_flags](data/piano_flags__zksT69H30c.csv)) and the figures of [grand-pad-leftovers](grand-pad-leftovers.md).
- **Follows:** [web-hardware-answers](web-hardware-answers.md) row 6, which found the A:41 and A:45 names in v1.46.
- **Question:** which factory set did the keyboard of the video play, and what does that change for the comparisons already made?

No constant and no default changed.

## 1. Answer

| Item | Finding | Tag |
|---|---|---|
| OQ56 | The Muziekbundel video (`z0UQuhlwkWI`) shows the RevJ v1.46 names in **77 of 77** slots (A:11 to A:88, B:11 to B:25; A:72 and A:82 differ by a trailing space in the file). v1.66 matches 74 (A:41, A:45, B:16 differ) | VERIFIED (file read); names read from the OLED by eye |
| Part A video (`_zksT69H30c`) | Matches neither file: 48 of 64 Bank A names in v1.46, 47 in v1.66. A third set. A:41 `Bright Imperial` and A:43 `Grand Pad` match v1.46 by name; A:45 reads `Hybrid Brass` (v1.46 `Hybrid Brass II`) | VERIFIED (same check); content of that set unknown |
| Earlier Muziekbundel clips | No number changes. 12 of the 13 programs of [ref-video-z0uqu](ref-video-z0uqu.md) are byte identical in both files. `Velvet Grand` (piano `Lrg` in v1.46, `Med` in v1.66) and the A:11 `NS4 Palette` clip (3 bytes no decoder field reads) render **byte identical** on the clip notes | VERIFIED (`cmp` of renders) |
| Displayed settings | The recorded panel readings (A:11 reverb, A:28 Boxxx) belong to programs with the same decoded fields in both files, so only the names tell the sets apart | VERIFIED |
| OQ21b | The `Grand Pad` synth layer and both effect racks are the same in both files. Only piano A differs: `White Grand XL 6.3` (v1.46) against `Astoria Grand Lrg 6.1` (v1.66). The factory set does not explain the tail through reverb settings | VERIFIED |

## 2. Program differences

Bytes 24 to 27 (checksum) differ in every changed file. Decoded with `ns4 convert --to-json` (879 fields).

A:41, v1.46 `Bright Imperial` against v1.66 `Astoria Grand` (7 fields; section piano only, one audible layer):

| Field | v1.46 | v1.66 |
|---|---|---|
| Piano A sound | `Grand Imperial Lrg 6.1` | `Astoria Grand Lrg 6.1` |
| Piano A timbre | Bright | Off |
| Piano A dyn comp | 1 | 0 |
| Piano FX A amp | on (type 0, drive 0) | off |
| Piano FX A reverb amount | 0.331 | 0.181 |
| Synth C sample (layer off) | unresolved id | `Spitfire String Quintet 4.2` |

`Bright Imperial` is not in v1.66 under any slot. B:21 `Koln Grand` also uses `Grand Imperial` in v1.46 and `Astoria Grand` in v1.66.

A:45, v1.46 `Hybrid Brass II` against v1.66 `Supreme Mdrn Whl`: two unrelated programs, 221 of 879 fields differ. v1.46 scene I is synth only with three layers (sample `Brass Section Pop 3`, SuperSaw unison 2 at 392 Hz, sine at 392 Hz), amp and reverb type 2 at 0.32 per layer; v1.66 has two sample layers (`Supreme Modern`). `Hybrid Brass II` is not in v1.66. `Brass Section Pop 3` differs between the files only in header bytes 14 and 15.

Sounds: 35 piano files are common with equal CRC, 3 differ on each side (v1.46: `Bright Grand Med`, `Grand Imperial Lrg`, `Velvet Grand Lrg`). 181 sample names are common; 73 of them have a different CRC, and all 73 differ only in header bytes 14 and 15 (the library location), so the sound data is the same (VERIFIED, byte compare).

## 3. Core renders against the recorded level of Part A

`ns4 render-patch` with the committed Transkun notes, velocities and pedal. The LLE rows replay the same stream through `lle_engine_run`. The A:41 window stops at 1137 s: the map is +-2 s and the two notes at 1137.96 s may already be A:42. Hardware level is the mono RMS per second of the recording. `offset` is the median of emulator minus hardware (it includes the unknown video gain), `sd` its spread and `r` the correlation of the two envelopes. EMPIRICAL, and partly circular: the notes come from the same audio.

| Window | Render | offset dB | sd dB | r |
|---|---|---:|---:|---:|
| A:41, 1128 s, 9 s | v1.46 core | +4.2 | 2.2 | 0.89 |
| | v1.66 `Astoria Grand` core | +3.4 | 2.8 | 0.88 |
| | v1.46 LLE | -8.6 | 4.1 | 0.89 |
| | v1.66 LLE | -6.2 | 3.8 | 0.93 |
| A:43, 1171 s, 30 s | v1.46 core | +1.1 | 2.4 | 0.77 |
| | v1.66 core | +2.5 | 2.4 | 0.76 |
| A:61, 1708 s, 25 s | v1.46 core | -1.1 | 1.6 | 0.86 |
| | v1.66 core | -1.0 | 1.6 | 0.86 |
| A:45, 1242 s, 10 s (silent after 1251 s) | v1.46 core | -4.1 | 5.0 | -0.39 |
| | v1.66 `Supreme Mdrn Whl` core | -11.8 | 6.5 | -0.31 |
| | v1.46 LLE | -16.3 | 5.4 | -0.22 |

The level envelope does not tell the two sets apart. The LLE output level is not calibrated (the piano path is a unity stand in, SMP bus tap), so its offsets mean nothing. The A:45 window does not follow the recording with either file.

## 4. Version against version (no hardware audio)

v1.46 minus v1.66, same notes. Bands are relative to each render's total, dB. `width` is side over mid.

| Window | Path | 20-120 | 120-400 | 0.4-1.5k | 1.5-3k | 3-8k | width v1.46 / v1.66 |
|---|---|---:|---:|---:|---:|---:|---|
| A:41, 28 s from 643 s (Muziekbundel, ends before A:42 at 672 s) | core | +1.7 | +1.1 | +1.1 | +6.6 | +3.5 | 0.43 / 0.55 |
| A:41, 9 s from 1128 s | core | +3.1 | 0.0 | +1.4 | +1.9 | -1.2 | 0.50 / 0.59 |
| A:41, 9 s from 1128 s | LLE | +0.6 | -2.0 | +2.3 | +2.4 | +0.7 | 0.47 / 0.58 |
| A:45, 14 s from 727 s | core | +6.5 | -0.9 | -2.0 | +0.5 | +10.6 | 0.31 / 0.22 |

Core and LLE agree that `Bright Imperial` is narrower than the v1.66 slot and has more between 0.4 and 3 kHz. From 3 to 8 kHz the sign changes with the window and path, so no claim is made there. On the A:45 window the LLE is brighter than the core (centroid 932 against 616 Hz, one run, not investigated). No recorded hardware spectrum of A:41 or A:45 exists, so no band is scored.

One held C4 at velocity 100, LLE against core ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) method, gap core minus LLE, wet). The two piano only programs need `--irq-tick-step 1` (without it ARM0 faults with `irq_unfinished`).

| Program | colour gap dB | tail LLE / core dB | width LLE / core dB |
|---|---:|---|---|
| v1.46 `Bright Imperial` (piano) | 2.9 | 4.3 / -9.2 | -6.9 / -7.9 |
| v1.66 `Astoria Grand` (piano) | 1.8 | 3.3 / -13.7 | -5.5 / -6.0 |
| `Grand Pad`, both files (synth only in this routing) | 15.2 | -8.3 / -7.0 | -6.9 / -28.6 |
| v1.46 `Hybrid Brass II` | 2.5 | -9.0 / -6.0 | -7.3 / -13.2 |
| v1.66 `Supreme Mdrn Whl` (sample stand in) | 8.6 | -19.9 / -19.6 | -15.4 / -15.2 |

The `Grand Pad` colour and width gaps are the known synth layer ones and were not investigated here.

## 5. OQ21b: Grand Pad tail and width

Segment `pianopad_grand` (Part A, 1171 s, 30 s), same method as [synth-stereo-path](synth-stereo-path.md) s3. Hardware: width 0.54, T60 13.43 s, hold -3.23 dB, release -0.76 dB.

| Render | width | T60 s (quartiles) | hold dB | release dB |
|---|---:|---|---:|---:|
| v1.66 default | 0.47 | 14.7 (5.3 to 16.5) | -3.97 | -2.39 |
| v1.66 `--synth-stage-unison` | 0.62 | 7.5 (3.5 to 9.6) | -3.67 | -3.49 |
| v1.66 `--legacy-synth-sustain-pedal` | 0.52 | 6.0 (5.0 to 9.4) | -5.35 | -4.61 |
| v1.46 default | 0.36 | 7.8 (5.6 to 26.9) | -2.57 | -2.34 |
| v1.46 `--synth-stage-unison` | 0.55 | 6.6 (3.2 to 13.1) | -4.10 | -2.08 |
| v1.46 `--legacy-synth-sustain-pedal` | 0.41 | 5.6 (5.3 to 7.2) | -3.41 | -4.24 |

- The v1.66 widths reproduce the earlier note (0.624 with stage unison, 0.523 without the synth pedal hold).
- The piano file moves the mix width by 0.07 to 0.11. With the v1.46 piano the default is 0.18 under the hardware and stage unison closes it (0.55 against 0.54). With the v1.66 piano the default is 0.07 under and stage unison is 0.08 over. Which piano the Part A keyboard held is not known (ASSUMED either way), so this does not decide the `--synth-stage-unison` default.
- The T60 median cannot resolve the tail: its quartiles span up to 21 s on 13 to 22 releases, and 13.4 s lies inside the spread of the v1.46 default. The "6.7 s against 13.4 s" of D93 predates the synth pedal hold being the default; the v1.66 default now reads 14.7 s.

## Implications

- Compare Muziekbundel clips of A:41, A:43, A:45, A:61, B:16 and B:21 with the RevJ v1.46 file. The other 71 slots of that video can keep v1.66 (VERIFIED). Their programs decode to the same fields, and every piano and sample the renderer resolves for them is the same sound data. 10 of them use sample files that differ only in bytes 14 and 15 (A:12, A:37, A:53, A:65, A:74, A:78, A:85, B:15, B:18, B:25); held notes 36, 48, 60, 72 of those 10 render byte identical from both files.
- Do not read a Part A difference as an engine gap before knowing that the program is the same: that set is neither file.
- OQ56 is closed. OQ21b stays open for the width default and needs a tail measure that works on a pedalled clip.

## Follow-ups

1. With the video audio available locally, add A:41 (643 s) and A:43 segments rendered from v1.46 and score the bands.
2. Find the factory restore that matches the Part A names, if Nord still publishes it.
3. A tail measure for OQ21b on a clip with a full release and no pedal.

## Reproduce

```bash
curl -o "$D/revj.ns4b" "https://assets.nordkeyboards.com/media/documents/JhgKNoap/Nord%20Stage%204%20Factory%20Restore%20RevJ%20v1.46.ns4b"
ns4 backup "$D/revj.ns4b" --list ns4p
ns4 backup "$D/revj.ns4b" --extract "Program/Bank A/Bright Imperial.ns4p" W/a41.ns4p && ns4 convert W/a41.ns4p --to-json
# events: emu_events.segment_stream('transkun', VIDEO, {'at_s': .., 'duration_s': ..}, out)
NS4_WAVE_TABLES=<OS 1.66 update .exe> ns4 render-patch "Program/Bank A/Grand Pad.ns4p" --backup "$D/revj.ns4b" --events E.json --wav W/a43.wav
uv run python tools/lle_full_census.py run --work W/lle --lle-dir DIR --backup "$D/revj.ns4b" --only-file only.txt
```

The program slot is the u16 at file offset 14 (`(page - 1) * 8 + (program - 1)`).
