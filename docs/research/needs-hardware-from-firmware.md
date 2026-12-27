# Which "needs hardware" items the firmware can answer

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS updates v1.46, v1.52, v1.60, v1.66 and v1.68 from nordkeyboards.com (`tools/nord_os_urls.py`), unpacked with `ns4 inspect`; the ARM harness and the SHARC listings on v1.66; the [official update history](https://www.nordkeyboards.com/update-history/nord-stage-4-update-history/). [web-hardware-answers](web-hardware-answers.md) is not repeated.
- **Question:** which items marked as needing hardware can be answered from the firmware?

Verdicts:

| Verdict | Meaning |
|---|---|
| **FW** | the firmware answers it |
| **HW confirms** | the firmware determines the behaviour; a recording would only check the emulation of it |
| **FW cannot** | the answer is not in the firmware |
| **Open** | the firmware should answer it; not traced yet |

"Run" means run for this note. "Once" means run with a script that is not committed, so treat it as `EMPIRICAL`. "Cited" means existing research, not re-run.

## Delay feedback effects (PR 1592, OQ92)

| Item | Verdict | Evidence |
|---|---|---|
| Is the first, dry note processed? | **FW**: yes. HW confirms | The delay rewrites its buffer with dry plus repeats and each effect is a second stage on that buffer; a delay dry gain of 0 silences the output ([fx-delay-flam](fx-delay-flam.md) s4, [fx-delay-space](fx-delay-space.md) s3). Cited |
| OQ92: `FLAM` offset | **FW**: 41.4 / 82.7 ms. HW confirms | The line holds two frames per word; the tap offsets (1,795 and 3,591 words on a synth unit) read as one frame per word would give the 20.7 / 41.4 ms of the names. The main delay uses the same short-float packing with a two-word stereo slot, and its echo lands at the ARM's time ([fx-delay-time](fx-delay-time.md) s3), which is evidence for the packing model. So the offset is twice the name. Cited and re-read in the `0x123A3E` listing |
| OQ92: which channel is late | **FW**: the first one, left in the bus layout. HW confirms the output wiring | The stage delays the first word of each frame; bus 0 is `[L0 R0 L1 R1 ...]` ([lle-fx-stage-install](lle-fx-stage-install.md), `VERIFIED` listing). Cited. The manual speaks of an offset right channel: with left late, right is early |

## Pedals and programs

| Item | Verdict | Evidence |
|---|---|---|
| OQ54: pedal of Wah PED | **FW**: CC 11, not CC 4; with no pedal moved the Rate knob. Pedal jack not emulated | `tools/arm_wah_ped.py`. Run. PR 1604 fixes the opt-in load |
| Pump PED, CC 87 | **FW**: one press per rising edge; release writes nothing | ARM run of type 11. Once |
| OQ55: is Lyle Lead J3 layer B on? | **FW**: yes, both zone bytes set and a note makes 2 synth voice events (Bounce Clav: 1, its layer B is off in the program) | Program load on the ARM. Once. The silent layer in the ablation run is a harness gap. DSP audio not checked |
| Arp gate (OQ32), OQ73 Dyn Comp / Soft Release / String Res gates, OQ34 rate defaults, OQ21c reverb routine | **FW** (already); HW confirms | [arp-gate-flag-trace](arp-gate-flag-trace.md), [piano-dyncomp-soft-release](piano-dyncomp-soft-release.md), [fx-mod-call-rate](fx-mod-call-rate.md), [reverb-lle-double](reverb-lle-double.md). Cited |

## Panel, clock and presets

| Item | Verdict | Evidence | Port |
|---|---|---|---|
| OQ65 tempo range | **FW**: 30..240 on the panel | the MASTER CLOCK dial stops at 30 and 240 (once); `Edt_Com_kMasterClockRate` is 30..240 ([arm-edit-params](arm-edit-params.csv)). 285 is only the width of the program field | the dial still goes to 300 |
| Tap tempo | **FW**: four taps, mean of the intervals, at most 240 | taps on the booted ARM MASTER CLOCK key at chosen timer values. Run; `tools/arm_tap_tempo.py` ([master-clock-tap](master-clock-tap.md)): the mean of the last four intervals | D1617, `--legacy-tap-tempo` opts out |
| OQ65 KB Sync | **FW**: `Off`, `Soft`, `Hard`. Hard restarts on the first key after all keys were up; Soft only if at least one beat passed since the last key up | run of `0xC023B3DC` and `0xC023CB40`, 21 cases (once) | the engine restarts on value 2 only; value 1 is not modelled |
| OQ65 external MIDI clock | **FW**: 25..397 BPM accepted; 0.96 old + 0.04 new, median of 3 for outliers, snap after a consistent window | handler `0xC023D914`, run; the window rule partly from the listing (once) | the engine takes a one beat mean (`ASSUMED`, D1573) |
| OQ13 double tap | **FW**: 300 ms, press to press | the word 300 counts units of 24 ticks of the 24 kHz timer, `0xC007B204` (once) | `DOUBLE_TAP_MS` is already 300 |
| OQ13 key poll step | **FW** (nominal): 5.33 ms, not 6, so a 500 ms table hold is about 443 ms | the poll `0xC0082EC8` runs every 128 ticks (once) | none |
| OQ13 LED ladders | **FW**: 12 LEDs on level ladders, 8 on drawbars | pot inputs swept, LED buffers read (once) | the engine telemetry says 11 segments |
| OQ13 pot after a program load | **FW** for one level pot: no pick-up, the first movement applies the pot position | run on `Level Piano A` (once); the stored value was not read back | the panel model has a pick-up rule |
| OQ27 is a program linked to a preset? | **FW**: yes, a position and a name hash per Organ, Piano and Synth layer. The Synth position layout is not confirmed | name hashes of the factory presets found in the factory programs (once) | none |
| OQ27 printed number | **FW**: `bank+1:location+1`. The manual's 1:27 and 2:53 match neither RevJ v1.46 nor RevK v1.66 | format site `0xC015E2F4` (static) | none |
| OQ63 CC82 / CC115 / CC85, NRPN table | **Open** | not traced | none |

## Audio items of audio-remaining section 3

| Item | Verdict | Note (cited unless said) |
|---|---|---|
| Filter rows, HighPass drive | HW confirms | [synth-filter-drive](synth-filter-drive.md); the native against LLE harmonic gap is a porting item |
| FM and WAVE programs | HW confirms | [fm-wave-lle-compare](fm-wave-lle-compare.md) |
| Effect cabinets | **FW** | PR 1596 |
| Single-note B3 and percussion, Vox attack, sustain release | HW confirms | [organ-percussion-consumer](organ-percussion-consumer.md), [arm-vox-key-timing](arm-vox-key-timing.md), [synth-sustped](synth-sustped.md) |
| Piano filters, panel wheel | HW confirms | wheel law in [panel-analog-inputs](panel-analog-inputs.md); filters not re-checked |
| Organ and piano level at a known fader (OQ86) | Digital chain mostly **FW**; analog output level **FW cannot** | The start-up volume word `DM 0xB6518` comes from the Master Level pot, `(v/127)^2` ([panel-analog-inputs](panel-analog-inputs.md) s1), so that part of OQ86 is answered |
| Reverb tail, synth width on `Grand Pad` (OQ21b) | Mapping **FW**; the recording gap **FW cannot** | the piano on the recorded keyboard is unknown |
| OQ91: pedal noise recordings | **FW cannot** | the recordings are companion files that no public download holds ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md) s6) |

## OS update history leads

| Lead | Verdict | Finding | Port |
|---|---|---|---|
| v1.30 string release | **FW** how it is enabled; DSP envelope **Open** | `\0sty` byte 95 = 1 (with one of bytes 92..94) turns it on; bytes 96..104 are three per-key curves. The parser (`0xC01D2440`) makes the third curve replace the release; the other two go to a second per-key table (`DM 0xB19C8`, sender `0xC01BBE4C`) read at note-on by PNO core 2 (pc `0x12055A`). Once (parser), static listing (DSP) | Only the release knob is ported. The second stage is not |
| v1.30 "56 voices for Sample Synth" | **Closed** | 56 is the number of sample records, 1 a voice and 2 or 3 under Unison; voices stay at 48 ([synth-voice-pool](synth-voice-pool.md) s2.4, ARM and LLE). Ported (D1689) | None |
| v1.52 Vox treble | **FW** | the drawbar 9 tone tables first appear in v1.52 and are the same through v1.66 (image comparison, once) | Already ported (`organ/vox_output.rs`) |
| v1.52 Vox key onset | **FW** | the stagger table first appears in v1.52 | Already ported (`organ/vox_timeline.rs`) |
| v1.52 Farfisa key onset | **FW** | weights at ticks 3 / 17 / 47, key-up reversed ([keydown-zones](keydown-zones.md) s6.3). Cited | Not ported: the opt-in Farfisa stage writes all weights at once |
| v1.60 sample voice allocation | **Open** | the caps do not change between v1.52 and v1.60; `0xC01DFEE8`, `0xC01DE938` and `0xC01EC5CC` (v1.60) are largely rewritten | The engine's steal rule was measured with analog voices only |
| v1.24 noise with delay feedback and reverb | not traced | a bug fixed before the first OS analysed here | none |

## Other rows

| Item | Verdict | Note |
|---|---|---|
| OQ78 `kSmpDynamic` | DSP behaviour **FW** (already, [sample-style-chunk](sample-style-chunk.md)); zone choice and panel labels **Open** | `--sample-pitch fw` already follows the measured words |
| OQ80 Unison on samples, OQ81 vibrato range per sample | **Open** | ARM and DSP behaviour. For OQ81, `\0sty` bytes 8 and 9 reach the layer block but no DSP word |
| OQ16 per-key `A` | **Open** | the ARM key-down burst |
| OQ46 resonance scale | not a hardware item | a re-score against the existing video |

## Implications

- Most "needs hardware" items are firmware questions. What the firmware cannot answer: the analog output level, recordings that are not in any download (pedal noise), and what was loaded on a keyboard in a public video.
- Where a recording is still useful it confirms the emulation (DSP frame packing, output wiring), it does not decide the behaviour.
- Rows marked "once" need a committed check before their port can become a default.

## Follow-ups

1. Trace the string release envelope on PNO core 2 (note-on `0x12055A`, table `DM 0xB19C8`), then port it.
2. ~~Run the sample voice allocator with a bound sample~~ done 2026-12-26: 48 voices, 56 records ([synth-voice-pool](synth-voice-pool.md) s2.4).
3. Port KB Sync `Soft`, the external clock smoothing and the Farfisa key stagger.
4. Commit checks for the rows marked "once" that get ported.
