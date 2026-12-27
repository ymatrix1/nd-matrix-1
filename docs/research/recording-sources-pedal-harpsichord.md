# Recording sources: pedal noise and harpsichord

- **Checked:** 2026-12-26 (native renders from `main` at `e6a25931c`, OS v1.66 factory bank).
- **Sources (third party, never committed):** the links below. Files are identified by size and SHA-256 so that a later download can be checked against the one measured here.
- **Question:** which recordings were used for the piano pedal noise and the French harpsichord, and how are the numbers reproduced?

Links only: no usernames, post text or attachments. Never commit the files or anything cut from them.

## 1. Files measured

| File | Where to get it | Bytes | SHA-256 | Format |
|---|---|---:|---|---|
| `IMG_0158.mov` | Attachment `id=17768` of the forum thread <https://www.norduserforum.com/viewtopic.php?t=24421> ("Nord Stage 4 - Pedal Noise"), link `https://www.norduserforum.com/download/file.php?id=17768`, downloaded by the owner in a browser | 48,994,337 | `1bd136fc0860a461b4c4a107562d4bb59e9c20216e8299a9c29bfc7f45c79a3a` | 25.8 s, H.264 1080p, AAC mono 44.1 kHz |
| `audio.m4a` (Triple Pedal 2 demo, audio) | <https://www.youtube.com/watch?v=NHSKScLaIco>, fetched on the owner's PC with the owner's approval | 7,530,145 | `7ba553b90dc9bdad6938cd08099021ec94494e10395b9ecd127adf89ecb19029` | AAC stereo 44.1 kHz, 465.5 s |
| `video.webm` (same demo, picture) | The same link | 14,925,623 | `12701cede96e4b3e78b0874bbe7d3594174888a5ecca2d106112f274e8e56f17` | 640x360; only the pedal meter is read from it |
| `audio.webm` (second Triple Pedal 2 video, audio; pedal noise from 2:04) | <https://www.youtube.com/watch?v=SJROyyBeUI0>, fetched on the owner's PC; link from the owner | 13,187,399 | `b9d2fc764f0b7c1005672e0bb892a6921d0a1c4a4e3541524a0d94f9783fca16` | Opus stereo 48 kHz, 822.3 s |
| `triple_pedal_2_max.webm` (second video, picture) | <https://www.youtube.com/watch?v=SJROyyBeUI0>, fetched on the owner's PC | 808,876,170 | `1a0238bfd545616ec9dc20bd61f7b131002af095a9c65355a9f4bb65fffbf3aa` | AV1 3840x2160, Opus audio identical to `audio.webm`; pedals not in view |
| Captions of that video (SubRip) | The same video | 22,007 | `9a6cb20ea827a5d403cc3e5a066a0d16813f6a6dcbe751a3904db9636f02ecf6` | Read for when the narrator demonstrates the pedal (116 to 147 s); no text is committed |
| `French4.mp3` | Demo on <https://www.nordkeyboards.com/sounds/piano-library/french-harpsichord-1d/> | 1,341,566 | `cd1a235ae2e7be3ab55593c97aebf7d8f76aaa7e179770e39050c866bb395e44` | MP3, 33.4 s |
| `Clav_Key_Off.mp3` | Attachment in <https://www.norduserforum.com/viewtopic.php?t=5278> (Nord Stage 2, Italian harpsichord key-off layered with Clavinet) | 728,361 | `ff9f0b80b42f0749dfd8544946fc2dc24ffebdc1126d3595cdc7c4052473857a` | MP3, 36.3 s |

Strip the `sid=` parameter from any forum link: it is a login session.

`IMG_0158.mov` shows a Stage 4 73 with a Kawai F10-H pedal, pedal type SP-2, `White Grand`, `PED NOISE` on. It is a phone recording: the microphone, the speakers, any gain control and the pedal's own mechanical noise are all in it.

## 2. Events in `IMG_0158.mov`

Extract the audio with `ffmpeg -i IMG_0158.mov -vn -ac 1 -ar 44100 -f f32le a.raw`.

| Time, s | What the video shows | Peak, dBFS | Against the chord peak, dB |
|---|---|---:|---:|
| 1.55 to 3.0 | A chord (strongest partials 147, 175, 349, 440 Hz) | -2.9 | 0 |
| 4.05 to 5.1 | Foot press and release | -35.8 | -33 |
| 5.6 to 6.6 | Foot press and release | -35.4 | -33 |
| 7.1 to 8.1 | Foot press and release | -36.0 | -33 |
| 16.75 to 17.8 | Foot press and release | -34.8 | -32 |
| 20.6 to 23.1 | Pedal type toggled in the menu, no foot: thud | -3.7 | -1 |
| 23.05 to 25.7 | The same: thud (attack at 23.12 s; corrected 2026-12-26) | -3.7 | -1 |

- Noise floor (0.1 to 1.4 s): -66 dB RMS.
- Thud: strongest component 78 Hz; the 50 ms RMS window is 5 to 8 dB under its maximum after 0.5 s and 15 to 17 dB under after 1 s.
- Level numbers are **EMPIRICAL**: one take, chord velocity unknown.

## 3. Native renders against it

Program `Program/Bank A/White Grand.ns4p`, chord MIDI 50, 53, 57, 65, 69, 72 at velocity 80 from 0.3 to 1.9 s (`chord.json`, the `--events` format of `ns4 render-patch`), pedal pressed at 3.0, 4.4 and 5.8 s and released 0.9 s later, CC64 ramped in 8 steps over 0.3 s:

```bash
cc=$(python3 -c "
o=[]
for t in (3.0,4.4,5.8):
    for k in range(1,9):
        o.append('--cc 64:%d@%d'%(min(127,16*k),int((t+0.3*k/8)*48000)))
        o.append('--cc 64:%d@%d'%(max(0,127-16*k),int((t+0.9+0.3*k/8)*48000)))
print(' '.join(o))")
ns4 render-patch "Program/Bank A/White Grand.ns4p" --backup BANK.ns4b --events chord.json --velocity 80 --frames 355200 $cc --wav default.wav
ns4 render-patch "Program/Bank A/White Grand.ns4p" --backup BANK.ns4b --events chord.json --velocity 80 --frames 355200 $cc --salamander-pedal-noise --wav salamander.wav
```

Peak of each press (0.6 s window) and release (0.45 s window) against the peak of the chord:

| Render | Press, dB | Release, dB |
|---|---|---|
| Default model | -16 to -14 | -21 to -20 |
| `--salamander-pedal-noise` | -32 to -29 | -37 to -34 |
| Recording (section 2) | -33 to -32 | not separated from the press |

With an instant CC64 jump instead of the ramp the default press is -7 to -5 dB and the Salamander press about -25 dB.

## 4. Links not measured

| Link | Subject | State |
|---|---|---|
| <https://www.youtube.com/watch?v=G2PasWd3o-k> | Stage 2 EX string resonance and pedal noise | Not opened |
| <https://www.norduserforum.com/viewtopic.php?t=24520> | Which pedals give pedal noise | Not opened |
| <https://www.norduserforum.com/viewtopic.php?t=14012&start=30> | Sustain pedal with pedal noise | Not opened |
| <https://www.norduserforum.com/viewtopic.php?t=19207> | Pedal noise for all sustain pedals | Not opened |
| <https://www.norduserforum.com/viewtopic.php?t=17122> | Triple pedal MIDI events | Not opened |
| <https://www.norduserforum.com/viewtopic.php?t=26272> | "Harpsichord?" | No attachment |
| <https://www.norduserforum.com/viewtopic.php?t=7896> | French harpsichord manuals | No attachment |
| <https://soundcloud.com/nordkeyboards/sets/nord-piano-library-french> | French harpsichord playlist | Empty or unavailable |

## 5. Forum threads already downloaded for local analysis

`https://www.norduserforum.com/viewtopic.php?t=N` for N = 23365, 23729, 23867, 23897, 24069, 24266, 24350, 24443, 24461, 26030, 26120, 26241, 26264, 26465, 26468, 26752, 26877, 26947, 27487, 27986.

## Implications

- Against this recording the default pedal noise is about 17 dB too loud and the Salamander voicing is close in level. The default is unchanged: the owner chooses after listening.
- The thuds are the only events without foot noise, so they are the best source for the spectrum and decay.

## Follow-ups

- `tools/pedal_noise_fit.py` derives the video voicing from the demo ([piano-pedal-noise-compare](piano-pedal-noise-compare.md) s5).
- A line-out or headphone recording of pedal presses and releases on a Stage 4, soft and hard, with no notes.
