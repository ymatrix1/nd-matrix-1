# Nord Piano Library demos: French Harpsichord, and pedal events on grands and uprights

- **Checked:** 2026-12-26 (`main` at `e6a25931`, OS v1.66, factory bank RevK v1.66)
- **Sources (downloaded locally, never committed):** the demo audio of the [French Harpsichord 1D](https://www.nordkeyboards.com/sounds/piano-library/french-harpsichord-1d/) page (one mp3, 33.4 s) and 57 demo files from 27 grand and upright pages of the [Nord Piano Library](https://www.nordkeyboards.com/sounds/piano-library/); Transkun 2.0.1 for harpsichord notes; ffmpeg 6.1.1; `ns4 render-patch` of the factory `French Harpsi` program. Measures: [`tools/library_demo_events.py`](../../tools/library_demo_events.py) (s4). Links, sizes and checksums: [data CSV](data/library-demos-harpsichord-pedal.csv).
- **Question:** what do these demos show about the harpsichord sound against our render, and is there an isolated pedal event that [piano-pedal-noise-compare](piano-pedal-noise-compare.md) (signature banks only) missed?

Every number is **EMPIRICAL**. No default or constant changed. Which instrument, effects and settings made any of these demos is not stated.

## 1. French Harpsichord

Notes, velocities and pedal are estimated from the audio. The program adds a Stage reverb.

| What | Result |
|---|---|
| Key-off | The default render is far too loud |
| Timbre | Default within 3 dB in every octave, 63 Hz to 16 kHz |
| Held decay | Final chord within 2 dB over 1.5 s |

**Key-off**, level 150 ms after the release against the 0.3 s before it (dB):

| Release | recording | default | `--legacy-piano-keyup` | plus `--legacy-reverb-ring-words` |
|---|---:|---:|---:|---:|
| 16.6 s | -19 | +9 | -13 | -16 |
| 31.1 s (final chord) | -14 | +7 | -7 | -8 |

- The default is 21 to 28 dB above the recording.
- With both switches the first 400 ms stay 1 to 7 dB above it. The demo's effects are unknown, so the rest is not attributed.
- It agrees with [ep-classics-demos](ep-classics-demos.md), [walkthrough-video-hardware-check](walkthrough-video-hardware-check.md) and [web-recordings-piano-fx](web-recordings-piano-fx.md).

**Timbre** was measured in 120 ms windows after 10 note onsets that are clear of any release, because the loud key-off otherwise skews the average. Scaling the estimated velocities by 0.6 moves the upper octaves by up to 5 dB, so no finer claim is made.

**Cannot show:** the velocity law or the touch switches (no known velocities), absolute level, or a fair residual for the key-off.

## 2. Pedal events in the grand and upright demos

Searched: the lead before the first note, the tail after the last one, and quiet-floor transients elsewhere (10 ms windows, a rise of 10 dB, at least 20 dB under the file's loud level).

- **No page mentions pedal noise.** One page says its demo had reverb added. Whether a pedal noise file was loaded cannot be told.
- **Most transients are notes:** nearly all are strongly tonal, many at the same 89 s mark of the "Dynamic" demos.
- **One candidate**, not attributable:

| Demo | Time | Level | Energy | L/R correlation |
|---|---|---|---|---:|
| `Mellow_Bosendorfer_2` ([Mellow Upright](https://www.nordkeyboards.com/sounds/piano-library/mellow-upright/) page) | 0.13 to 0.45 s, before the first note | peak -59 dBFS, 46 dB under the demo's notes | 40 to 200 Hz, no harmonic series | 0.84 |

- It looks like a soft low thud. It could be a pedal press before playing, or room, handling or file noise. One event with no release to pair it with proves neither.
- `Black_Upright` has a fainter lead-in noise at 0.12 s (54 dB under the notes), then a soft F2 note at 0.55 s. Not usable.
- **Not used for tuning.** The finding of [piano-pedal-noise-compare](piano-pedal-noise-compare.md) s1 stands for the demos: no usable pedal event.

## 3. A pedal noise video from a real Stage 4

A video of a Stage 4 playing `White Grand` with Pedal Noise on, supplied by the owner (third-party pedal, Kawai F10-H, pedal type SP-2; phone microphone, chord velocity unknown). The orchestrator session measured the video; **this note's author did not open it**, so the hardware column is theirs and not re-checked. The renders were re-run here: factory `White Grand`, a 0.3 s `CC64` ramp, peak against an 80 velocity chord (C3 G3 C4 E4, C5 = 72).

| Peak against the chord, dB | Stage 4 video | default model | `--salamander-pedal-noise` |
|---|---:|---:|---:|
| Pedal press | about -33 | -15.7 | -29.0 |
| Pedal release | not reported | -13.9 | -36.2 |

- Video, also reported: toggling the pedal type gives a thud 1 to 6 dB under the chord, 78 Hz dominant (20.7 and 23.3 s).
- The default press is about 17 dB louder against the chord than on the video, the opt-in voicing about 4 dB.
- A phone microphone cuts low frequencies and may run a level control, and the chord velocity is unknown, so these are rough. The direction agrees with the recordings in [forum-two-grands-reverb-smp](forum-two-grands-reverb-smp.md) s4.
- **No default changes; the owner decides** ([D1424](../decisions/D1424-modelled-pedal-noise-is-the-default.md)).

## 4. Reproduce

| Source | Link | Bytes | SHA-256 |
|---|---|---:|---|
| Factory bank RevK v1.66 | [vendor download](https://assets.nordkeyboards.com/media/documents/UTQHpgLs/Nord%20Stage%204%20Factory%20Restore%20RevK%20v1.66.ns4b) | 3,143,490,731 | `287e80ddaf1725d0c59449aaa586d796eb9837e8e11910dce9d3ea4d19c55ab0` |
| The 58 demo files | [data CSV](data/library-demos-harpsichord-pedal.csv), one row each | | |

The video of s3 is not measured here; its record is in pull request 1754.

Download each CSV link into one directory (spaces as `_`), in git-ignored `.reference/`, and check it:

```text
python tools/library_demo_events.py hashes URLS.txt DIR        # URLS.txt: the url column
python tools/library_demo_events.py scan DIR/*.mp3 DIR/*.wav   # s2
```

Section 1, with `B` = the factory bank, `P` = `Program/Bank B/French Harpsi.ns4p`:

```text
ffmpeg -i French4.mp3 -ar 44100 -ac 2 h.wav
transkun h.wav h.mid && python tools/midi_events.py h.mid --out h.json
ns4 render-patch "$P" --backup "$B" --events h.json --frames 1700000 --wav def.wav
  (again with --legacy-piano-keyup as kup.wav, plus --legacy-reverb-ring-words as kupcap.wav)
python tools/library_demo_events.py keyoff h.wav 16.60 31.14   # also def.wav kup.wav kupcap.wav
python tools/library_demo_events.py colour h.wav h.json        # also def.wav; subtract the two
python tools/library_demo_events.py levels h.wav 29.4 0.25 7   # held decay, also def.wav
```

The velocity check of s1 scales every velocity in `h.json` by 0.6 and renders again.

Section 3 renders, on `Program/Bank A/White Grand.ns4p` with `--frames 192000`:

| Events file | Content |
|---|---|
| `ped.json` | `pedal`: entries `{"t": seconds, "value": CC64}` (as `tools/midi_events.py` writes), 0 to 127 in 21 steps from 0.5 s over 0.3 s, then 127 to 0 from 2.5 s |
| `chd.json` | `events`: keys 48, 55, 64, 72, velocity 80, 0.5 to 2.5 s |

```text
python tools/library_demo_events.py press ped_def.wav chd_def.wav      # press=-15.7 release=-13.9
python tools/library_demo_events.py press ped_salam.wav chd_salam.wav  # press=-29.0 release=-36.2
```

The `_salam` renders add `--salamander-pedal-noise`.

## 5. Owner-supplied files (measured 2026-12-27)

Downloaded from the owner's shared folder with the owner's approval. Forum threads: [t=26947](https://www.norduserforum.com/viewtopic.php?t=26947), [t=5278](https://www.norduserforum.com/viewtopic.php?t=5278) (not opened by an agent).

| File | Bytes | SHA-256 |
|---|---:|---|
| `jesus_NS4.mp3` | 2,561,044 | `03b6fa821a1fddabba14049d4d4bfa503dcce4787a29b582d9522c0e1d7643eb` |
| `i_cant_dance_NS4.mp3` | 1,214,170 | `4a84094d64e76a8ba7fbeba565f1801fd2fa84fb0435d2c9cf04bc3239d90080` |
| `thats_all_NS4.mp3` | 1,668,701 | `ca19140a1e9e7273ed8f9903614afb128294b549a842e920fae28cf396edf148` |
| `Clav_Key_Off.mp3` | 728,361 | `ff9f0b80b42f0749dfd8544946fc2dc24ffebdc1126d3595cdc7c4052473857a` |

**Thread 26947, pedal events.** `library_demo_events.py scan` on the three files finds no quiet-floor transient. Inside the gaps between the isolated sounds (10 ms windows, edges trimmed) the level stays at the floor:

| File | Gaps looked at | Median, dB under the loud level | Loudest window |
|---|---:|---:|---:|
| `jesus_NS4` | 6 | -80 to -76 | -69 |
| `i_cant_dance_NS4` | 3 | -72 to -70 | -60 |
| `thats_all_NS4` | 1 | -77 | -72 |

- The post reports Pedal Noise on for `Jesus`. **Whether a pedal was moved in any gap is not known**, so this neither confirms nor limits the hardware pedal level.

**`Clav_Key_Off.mp3`** (Nord Stage 2, Italian Harpsichord key-off layered with a Clavinet, 36.3 s): dense playing with no isolated release before 31 s, then a regular ticking pattern whose source cannot be told. It gives no key-off level to compare. Not used.

**`French4.mp3`** in the shared folder has the same SHA-256 as the vendor file of s1.

## Implications

- The loud key-up default now disagrees with recordings of acoustic pianos, electric pianos and a harpsichord. A change is the owner's call.
- Public Nord demos are unlikely to give the pedal noise. The video of s3 is the first pedal-only hardware evidence, at phone quality; a line recording would fix the level.

## Follow-ups

1. An owner recording: sustain pedal down and up, no notes, with the pedal noise file named.
