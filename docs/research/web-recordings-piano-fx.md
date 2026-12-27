# Public recordings for the piano, effects and level items

- **Checked:** 2026-12-26 (`main` at `2e718910`, OS v1.66, factory bank RevK v1.66)
- **Sources (downloaded locally, never committed):** the demo audio linked from the [Nord Piano Library pages](https://www.nordkeyboards.com/sounds/piano-library/) (137 files) and from the Stage 4 signature banks and six sound collections on nordkeyboards.com (183 files); the program files of the nine Stage 4 signature banks; the [Stage 4 specifications](https://www.nordkeyboards.com/products/nord-stage-4/specifications/) and [user manual v1.6x](https://www.nordkeyboards.com/wt/documents/951/Nord%20Stage%204%20User%20Manual%20v1.6X-Edition-N.pdf); web searches. Transkun for the four piano endings (note lists not committed), `ns4 render-patch`, `lle_engine_run` (`NS4_LLE_FIR_ACCEL=1`), [`tools/demo_tail.py`](../../tools/demo_tail.py).
- **Question:** is there public material that closes part of `ns4-zf7l`, `zyx9`, `vkfv`, `i0c8`, `strr`, `pdnr` or `lvc1` without the keyboard?

Every number is **EMPIRICAL**. No constant or default changed. New against earlier notes: the piano library demo endings, the reverb tails of the signature demos (measured without a note list) and the USB finding.

## 1. Result

| Bean | Found | Closes |
|---|---|---|
| `zf7l` held note | Two piano library demos end on a note or chord held 7.0 and 9.75 s, past the end of its stroke | The loop exists on hardware for these two sounds. The 10 s criterion stays open |
| `vkfv` reverb types | Signature demos end on Stage chorale (type 7) tails of 1.4 to 2.6 s | A comparison for Stage. **It disagrees with the default** (section 3). Hall has no clean tail |
| `i0c8` velocities | No capture at known velocities. The Stage 4 USB port carries no audio | M1 "USB capture" cannot be done on any Stage 4 (section 4) |
| `lvc1` level | No recording that states a level and a master setting | Nothing. Demo files are mixed audio of unknown gain |
| `strr`, `pdnr` | No isolated string resonance or pedal noise recording of a Stage 4 | Nothing. Links in section 5 |
| `zyx9` synth pedal release | No demo or page isolates it | Nothing. Demos carry no pedal information |

## 2. Held piano notes (`ns4-zf7l`)

Level in dB every 0.5 s from the window start, relative to the first window. Release is inside the last windows.

**[Pearl Upright](https://www.nordkeyboards.com/sounds/piano-library/pearl-upright/) demo** (`Pear_Upright_-_vastertorp_demo`), last note from 208.74 s: F1 alone (spectrum: partials at 43 Hz multiples), 6.98 s. Every root F1 stroke of `Pearl Upright Lrg 6.0` is 5.8 to 6.1 s long with the loop starting at 3.9 to 4.1 s.

| Source | Levels |
|---|---|
| recording | 0 -1 -3 -5 -6 -7 -9 -11 -12 -13 -15 -16 -17 -19, release -33 -43 -46 |
| core default | 0 -2 -3 -5 -6 -7 -9 -10 -12 -14 -16 -16 -17, release +2 +5 -20 |
| core `--legacy-piano-keyup` | 0 -2 -3 -5 -6 -7 -9 -10 -12 -14 -16 -16 -17, release -19 -18 -38 |
| LLE | 0 -4 -3 -5 -6 -7 -9 -10 -12 -14 -16 -16 -17, release +3 +5 -18 |

- The recording is still sounding, on the same slope, after the stroke would have ended (about 6.0 s): the instrument loops it. This assumes the demo used a sample of the same length, at the 35 kHz storage rate.
- Core, LLE and recording agree within 1 dB from 1 s to 6 s (LLE 3 dB low in one early window). This covers loop entry and about 2.5 s of loop decay.

**[Silver Grand](https://www.nordkeyboards.com/sounds/piano-library/silver-grand/) demo** (`Silver_Grand_-_ABE_demo`), last chord from 52.7 s, five keys, sustain pedal down, lifted at 62.45 s. In `Silver Grand Med 6.1` the strokes of these keys are 4.2 to 6.1 s long with the loop starting at 2.8 to 4.4 s. Rendered with the factory `Pearl Upright` program and `Silver Grand Med 6.1` in place of its piano, so effects differ from the demo.

| Source (window from 53.4 s) | Levels |
|---|---|
| recording | 0 -5 -6 -8 -10 -10 -12 -14 -15 -17 -18 -20 -21 -22 -24 -26 -27 -29 |
| core, no pedal (pedal down gives the same shape) | 0 -5 -8 -10 -11 -12 -15 -17 -18 -20 -23 -23 -26 -28 -30 -32 -35 -36 |
| LLE, no pedal | 0 -5 -10 -14 -17 -19 -22 -25 -25 -28 -31 -31 -34 -36 -38 -40 -42 -44 |

- The recording also sounds past every stroke end.
- The core is within 3 dB for 4.5 s, then up to 8 dB low at 8 s. Not attributed: demo effects, compressor, sample version and string resonance are unknown.
- The LLE falls 15 dB further than the recording by 4 s, while the F1 case agrees. Cause not looked for; the SMP post stage of the harness is a stand-in ([lle-mixed-program-piano](lle-mixed-program-piano.md)). Do not use this run as a reference.

**Release.** Peak of the first 400 ms after release against the 0.5 s before it:

| | recording | core default | core `--legacy-piano-keyup` |
|---|---:|---:|---:|
| F1 | 0 dB | +32 dB | +9 dB |
| Silver Grand chord | -4 dB | +57 dB | +30 dB |

The loud key-up sample was already reported ([walkthrough-video-hardware-check](walkthrough-video-hardware-check.md), [ep-classics-demos](ep-classics-demos.md)). These are a third set of recordings saying the same, on two acoustic pianos. The Silver Grand figures also include the level the core has lost by then.

**Limits.** The library pages do not say which Nord played the demos, with what effects, or with which sample version. One take each. The loop seam was not examined.

## 3. Reverb tails (`ns4-vkfv`, OQ21c)

The synth layers of these programs release in 3 ms, so the straight fall after the last release step is the reverb. All four units are type 7 (Stage chorale). Fit: `demo_tail.py tail`.

| Demo (signature bank) | Delay on the reverb units | T60 recording | Default | `--legacy-reverb-ring-words` | `--legacy-reverb` |
|---|---|---:|---:|---:|---:|
| `Indie_Organic` (Jagerstedt) | off | **2.0 s** | 3.7 s | 1.2 s | 2.2 s |
| `Pitch_Saw_FLP` (Martins) | off | **2.6 s** | 4.8 s | 1.1 s | 2.1 s |
| `Paalsund_Wall` (Jagerstedt) | on | 2.0 s | delay hides the tail | | |
| `Wannabe_Guit` (Bliska) | on | 1.4 s | 4.0 s | 3.2 s | 3.2 s |

- The default renders are one C major chord through the demo's own program, not the demo's notes. A tail slope does not depend on the notes when the release is this short.
- The default agrees with the LLE: [reverb-lle-double](reverb-lle-double.md) has type 7 at T60 4.5 s (LLE) and 4.2 s (port). So this is **not a port gap**.
- The recordings sit between the two word sets on the two clean pairs: about half the default, about twice the captured words. The old engine FDN happens to be closest.
- [D1330](../decisions/D1330-reverb-ring-words-on-by-default.md) turned the default words on with no hardware tail recording. These are the first clean ones found. They do not say which word or length is wrong, and [reverb-lle-double](reverb-lle-double.md) warns that a missing ARM input would be wrong in the port and the LLE alike.
- **Against over-reading:** a producer can shorten a tail with a fade or a gate. Three authors end the same way, each tail is a straight line to digital silence (fit residual about 1 dB) and follows a release step, but a fade cannot be excluded. A change of default is the owner's call, and the next step is firmware work (which line lengths the ARM sends), not tuning.

**2026-12-26, later:** the LLE figures above ran one FX pass per two tone passes. At the firmware rate the tail halves and the native synth reverb now follows it ([reverb-call-rate](reverb-call-rate.md), D1725). The table was not re-rendered.

**Hall (type 8 and 9).** `Poly_Pulse` and `Ocean_Pad` (Alexander) end near T60 2.7 to 2.8 s against 7 to 8 s in the LLE table, but they mix types and delay, so they are not used.

## 4. Velocities and level (`ns4-i0c8`, `ns4-lvc1`)

- The specifications list "USB - type B connector for USB MIDI, Software Update and Sound Transfer" and four analog outputs; the manual's USB section says MIDI, OS updates and sound tools. **There is no USB audio.** M1 of [piano-oq20-lle-gap](piano-oq20-lle-gap.md) must be an analog line capture through an interface, so it can give the velocity law and relative levels, and an absolute level only with a calibrated interface and a stated master position.
- No sample pack or capture of a Stage 4 at known velocities was found.

## 5. Links for the owner

Not fetched, not watched. YouTube refused downloads from this container (HTTP 429 and a bot check). Forum pages are barred to this agent. Titles are as the search engine showed them.

| Link | Could serve |
|---|---|
| <https://www.youtube.com/watch?v=G2PasWd3o-k> "Nord Stage 2 EX - String Resonance and Pedal Noise" | `strr`, `pdnr` (older model) |
| <https://www.youtube.com/watch?v=PPb0Xdf464w> "NORD Tutorial - Reverb" | `vkfv` (model not checked) |
| <https://www.youtube.com/watch?v=BBg3FtPIMHo> "NORD Stage 4 Effects section part #5" | `vkfv` |
| <https://www.youtube.com/watch?v=mPWD8UNqJ5o> "Nord Stage 4 Tutorials ft. Dave Mackay" | `vkfv`, `zyx9` if a pedal is shown |
| <https://www.norduserforum.com/viewtopic.php?t=23062> string resonance in library sounds | `strr` |
| <https://www.norduserforum.com/viewtopic.php?t=27058> "Stage 4 Output Level too low?" | `lvc1` |

What would close each item from one owner of a Stage 4: a dry held note of 15 s and its release; one chord released into Stage and Hall at amount 127; a pad released with the sustain pedal; four notes at MIDI velocities 32, 64, 100, 127.

## 6. Reproduce

Put demos and bank bundles under `.reference/`. For a bank program, store the bundle's files in a zip named `all.ns4b` and render `Program/Bank X/<name>.ns4p` with `--backup all.ns4b`; the tail renders hold keys 48, 55, 64 at velocity 80 from 0.2 to 3.2 s (`--events`, `--frames 384000`).

```text
python tools/demo_tail.py held Pear_Upright_-_vastertorp_demo.mp3 208.8
python tools/demo_tail.py held Silver_Grand_-_ABE_demo.mp3 53.4
python tools/demo_tail.py tail Indie_Organic.mp3 25.5 26.4
python tools/demo_tail.py tail Pitch_Saw_FLP.mp3 34.0 34.6
python tools/demo_tail.py tail Paalsund_Wall.mp3 27.5 29.5
python tools/demo_tail.py tail Wannabe_Guit.wav 16.5 17.5
python tools/demo_tail.py tail RENDER.wav 2.9 3.3
```

## Implications

- `ns4-zf7l`: the loop is now backed by hardware audio on two sounds; decay law agrees on F1.
- OQ21c has a measured disagreement to explain before any more reverb tuning.
- Do not plan on a USB audio capture.

## Follow-ups

1. Trace which reverb line lengths and words the ARM sends on a full program load for type 7, against the ones the port uses.
2. Find why the LLE chord of section 2 decays early.
3. Loop seam and a held note of 10 s or more: needs an owner's recording.
