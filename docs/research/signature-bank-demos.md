# Signature sound bank demos against the core and the LLE

- **Checked date:** 2026-12-24 (core and tools built at `f33c8a270`; LLE passage renders of the first 15 demos from `633b19252`, of the other 10 from `f33c8a270`, and of Dirt 808 BA and AfroBean redone after the sample feed fix of #1483, [sample-pitch-census](sample-pitch-census.md) section 10; OS v1.66).
- **Sources (downloaded locally, never committed):** the nine Nord Stage 4 signature sound banks and their demo audio under `https://www.nordkeyboards.com/sounds/signature-sound-banks/<slug>/`, slugs `mr-klynik-stage-4-sound-bank`, `danny-lopez-signature-sound-bank`, `bryn-bliska-sound-bank-for-nord-stage-4`, `markus-jagerstedt-sound-bank`, `brandon-coleman-stage-4-sound-bank`, `filipe-martins-sound-bank`, `michael-bereal-sound-bank-ns4`, `sean-alexander-sound-bank-for-nord-stage-4`, `christian-almiron-sound-bank`. Download approved by the repository owner on 2026-12-24.
- **Question:** where does the emulator differ from the instrument on these demos, and is each difference a port gap (core against LLE) or something neither model has (LLE against recording)?
- **Data:** [signature-bank-demos.csv](data/signature-bank-demos.csv), [signature-bank-demos-tails.csv](data/signature-bank-demos-tails.csv), [signature-bank-demos-pitch.csv](data/signature-bank-demos-pitch.csv), [signature-bank-demos-pitch-moon.csv](data/signature-bank-demos-pitch-moon.csv), [signature-bank-demos-pitch-mikes.csv](data/signature-bank-demos-pitch-mikes.csv), [signature-bank-demos-velocity.csv](data/signature-bank-demos-velocity.csv), and the passages and switches in [signature-bank-demos.json](data/signature-bank-demos.json) (numbers and program names only). Tools: `tools/demo_notes.py`, `tools/demo_metrics.py`, `tools/demo_compare.py`.

Every number here is **EMPIRICAL**: one demo, one passage, notes estimated from the recording.

## 1. Result

Ranked by size and confidence. "Core" is the default render with `NS4_WAVE_TABLES` set.

| Rank | Difference | Programs | Core against LLE | LLE against recording | Confidence |
|---:|---|---|---|---|---|
| 1 | **Env To Pitch holds half its depth.** The core default settles 5.5 to 6.4 st off the note; the LLE settles on it | Pitch Saw FLP, Moon Slide BC, Mikes Whip Xtn (the only three of the 25 that use it) | port gap on all three | agrees on Pitch Saw (within 0.8 st along the scoop); not testable on the other two | **High** |
| 2 | **Unison is narrower than in the LLE, and `--synth-stage-unison` closes only part of it.** It does on Voyage BA (core mono, switch within 0.6 dB of the LLE) and i Saw it ALL (within 1.5 dB). It moves Synth Wav80 1 dB away, and leaves the audio of Nice PL and Klynikallin byte-identical, 3.3 to 3.4 dB narrower than the LLE (not shown that unison causes that gap). On Dirt 808 BA it closes part (core -88, switch -43, LLE -31 dB) | Voyage BA, i Saw it ALL, Dirt 808 BA, Synth Wav80, Nice PL, Klynikallin | port gap | Voyage BA and i Saw recordings 10 to 16 dB wider still | **High** on Voyage BA; medium elsewhere |
| 3 | **LLE and `synth-combo-cutoff` are darker than the recording** on an Lp12 1800 Hz bass; the core default is closest (colour 2.4 dB, -4.3 dB above 4 kHz) | Voyage BA | core brighter than LLE by 6.5 dB at 1 to 4 kHz, 12.4 dB above 4 kHz | LLE -17.2 dB above 4 kHz (`synth-combo-cutoff` -21.6) | Medium |
| 4 | **Synth layer of a piano program is darker than the LLE** above 1 kHz (Lp24 175 Hz with delay and reverb) | EP Filtro FLP (the synth layer of EP N Da Air agrees, so it is not general) | core -9.9 dB at 1 to 4 kHz, -21 dB above 4 kHz | not measurable (LLE has no piano here) | Medium-low |
| 5 | **LLE is brighter than the core at 1 to 4 kHz on B3 organ programs** (4.1 to 4.7 dB); where the recording can judge, it sides with the core | McJager B, Klynikallin, KlynikChuuch | LLE brighter | McJager B +4.4 dB, Klynikallin +3.5 (core -0.2 and -0.5) | Medium-low |

Withdrawn after review, when both channels were measured instead of the mix `(L+R)/2`:

- Pluck Penta FLP "both models brighter": the gap is at 1 to 4 kHz (not above 4 kHz as first written, where nothing is scored), and the core figure fell from +7.6 to +3.1 dB (LLE +11.4 to +6.8), inside its colour gap of 4 dB.
- i Saw it ALL "both models attack slower": the recording stays at 42 ms, but the core moved from 92 to 50 ms and the LLE from 77 to 108 ms. The measure is not stable on this passage.

Rank 1 is unchanged by the ten added demos and now rests on three programs. Rank 2 is narrower than first reported: the switch is not the whole answer.

Agreement worth recording: Synth Wav80 (wavetable, analog and SuperSaw layers) has core, LLE and recording within 1.3 dB of colour of one another.

Not found: a difference that can be pinned on the piano engine. Its colour gaps are inside the velocity uncertainty (section 4).

**Rank 1 is fixed (checked 2026-12-26):** [D1525](../decisions/D1525-pitch-envelope-falls-to-the-note.md) removed the 0.5 stop, so the default core falls to the note as the full LLE does (within 0.1 semitone, [synth-osc-env-pitch](synth-osc-env-pitch.md) section 7). The tables below describe the core before that change.

### 1.1 Rank 1 in numbers

Pitch of the lowest note of the first chord (MIDI units), time from the onset:

Pitch Saw FLP, inside its passage. Made by `demo_notes.py trace` (section 5); the table is [signature-bank-demos-pitch.csv](data/signature-bank-demos-pitch.csv).

| Time s | 0.15 | 0.25 | 0.4 | 0.6 | 0.9 | 1.2 | 1.8 | 2.5 |
|---|---|---|---|---|---|---|---|---|
| Recording | 43.25 | 45.12 | 46.47 | 47.22 | 47.82 | 47.94 | 48.01 | 47.67 |
| LLE | 44.02 | 45.43 | 46.63 | 47.42 | 47.89 | 47.98 | 48.02 | 47.98 |
| Core, `--legacy-synth-osc-env-morph` | 45.88 | 46.76 | 47.45 | 47.70 | 47.92 | 48.01 | 47.97 | 48.04 |
| Core default | 42.57 | 42.53 | 42.53 | 42.50 | 42.53 | 42.53 | 42.53 | 42.60 |

- Program: Env To Pitch, amount -0.55, decay 1050 ms.
- The core default is the firmware law of [D322](../decisions/D322-the-firmware-env-to-pitch-law-synth-osc-env-morph-is-the.md), whose envelope decay stops at 0.5 ([synth-osc-env-pitch](synth-osc-env-pitch.md) section 2, from recall captures run in the single core oracle).
- The other two programs that use Env To Pitch, one held key each (core and LLE only):

| Time s | 0.05 | 0.15 | 0.25 | 0.4 | 0.6 | 0.9 | 1.2 | 1.8 | 2.3 |
|---|---|---|---|---|---|---|---|---|---|
| Moon Slide BC, amount -0.72, key 48 (note 60): LLE | 55.93 | 57.54 | 58.16 | 59.02 | 59.65 | 59.87 | 59.96 | 60.01 | 60.02 |
| Core, legacy | 58.63 | 59.16 | 59.51 | 59.81 | 59.90 | 59.95 | 59.97 | 60.00 | 60.16 |
| Core default | 53.60 | 53.58 | 53.60 | 53.58 | 53.58 | 53.60 | 53.58 | 53.61 | 53.63 |
| Mikes Whip Xtn, amount +0.58, key 36: LLE | 42.44 | 39.01 | 36.39 | 36.13 | 35.91 | 36.00 | 36.00 | 36.00 | 36.09 |
| Core, legacy | 39.77 | 37.52 | 36.28 | 36.04 | 35.99 | 35.99 | 35.99 | 35.99 | 35.99 |
| Core default | 48.33 | 42.57 | 42.30 | 42.27 | 42.27 | 42.27 | 42.27 | 42.27 | 42.27 |

- The full LLE (ARM and DSP running together) decays to the note on all three. So the depth of the law fits (the legacy +/-12 st law is shallower on the way up than recording and LLE) and the 0.5 end level does not.
- Probable place to look: the decay threshold, which [D210](../decisions/D210-the-oracle-scales-the-amp-attack-index-by-floorw-g-128-and.md) records as an image default the ARM never writes. A capture that never sees a later write would keep 0.5. **ASSUMED**, not checked.

## 2. Method

1. Each demo is paired with the program of the same name. The names match one to one; the pairing is **not verified** by anything else (notes estimated from the recording play back on any program).
2. Notes: Transkun for piano; a YIN tracker (`demo_notes.py track`) for mono synth lines; chord reading (`demo_notes.py chords`) for sustained chords; per key templates rendered by the core (`tools/template_transcribe.py`) for organ, pads and some pianos. No note list is committed.
3. One passage of 5 to 7 s per demo (6 s for the ten added later, the window where the core's pitches agree best). Where the config says `auto`, the octave offset is the one whose render agrees best in pitch: Voyage BA -24, Dirt 808, Forte Lead and Three Lead -12.
4. The same notes, at velocity 90, go to the core (`ns4 render-patch`, default and candidate switches) and to the LLE (`lle_engine_run`, program recalled by the ARM from an EEPROM image).
5. Spectra and envelopes average the power of the left and right channels. Note estimation (step 2) still hears the mono mix.
6. Renders are aligned on their attacks. A 1 s window counts only when some renderer plays the recording's pitches (semitone spectrum cosine 0.80). **Share** is the fraction of windows that count.
7. **Pitch agreement** is the mean cosine of the whole passage. An LLE render under 0.70 is not used.
8. Colour is the gain removed third octave gap (render minus recording). Level is not compared.

## 3. Per demo

Colour in dB (lower is closer). "Core / LLE" is core against the recording / LLE against the recording. "C-L" is core against LLE, over its own share (1.00 unless given).

| Demo (bank, format) | Passage s, notes from | Share | Pitch agreement core / LLE | Colour core / LLE | C-L | Confidence | What the LLE cannot render |
|---|---|---:|---|---|---:|---|---|
| Pitch Saw FLP (Martins, MP3) | 0.2-7.1, chords | 0.88 | 0.71 / 0.89 | 7.1 / 5.0 (legacy switch 4.5) | 2.7 (share 0.12: pitch differs) | High for pitch, medium for colour | nothing; FX core units at half rate |
| Voyage BA (Lopez, WAV) | 0-7, YIN | 0.88 | 0.77 / 0.81 | 2.4 / 5.2 | 3.9 | Medium | nothing |
| i Saw it ALL (Lopez, WAV) | 4-9.2, templates | 0.83 | 0.90 / 0.91 | 1.6 / 0.9 | 1.7 (share 0.83) | Medium | nothing |
| Three Lead FLP (Martins, MP3) | 9.5-15.5, YIN | 0.86 | 0.82 / 0.80 | 4.8 / 3.6 | 2.5 | Medium-low | nothing |
| Forte Lead FLP (Martins, MP3) | 2-8, YIN | 0.86 | 0.81 / 0.84 | 4.7 / 2.6 | 2.3 | Medium-low | nothing |
| Pluck Penta FLP (Martins, MP3) | 6-12, templates | 0.86 | 0.84 / 0.80 | 4.0 / 3.9 | 2.7 | Medium-low | nothing |
| McJager B (Jagerstedt, MP3) | 7-13, templates | 0.57 | 0.79 / 0.76 | 4.3 / 5.2 | 4.1 (share 0.71) | Low (organ notes and rotary phase uncertain) | nothing |
| Wannabe Guit BB (Bliska, WAV) | 0-7, YIN | 0.88 | 0.88 / 0.67 | 3.1 / not used | not used | Low | the render does not hold the pitches; cause not found |
| Dirt 808 BA (Lopez, WAV) | 0-6.4, YIN | 0.75 | 0.85 / 0.84 | 1.0 / 2.3 | 2.4 (share 0.57) | Medium-low | nothing |
| EP Filtro FLP (Martins, MP3) | 13-20, templates | 0.12 | 0.73 / - | 4.1 / - | synth layer 5.5 | Very low against the recording | the piano (piano and synth do not run together) |
| Twilite EP (Bereal, MP3, decrackled) | 13-20, templates | 0.88 | 0.89 / - | 3.0 / - | synth layer 2.2 | Low (velocity, post-processing) | the piano |
| Pure (Klynik, WAV) | 13-20, Transkun | 1.00 | 0.86 / 0.52 | 3.8 / not used | not used | Low (velocity) | piano release: notes pile up |
| TripVibe (Klynik, WAV) | 13-20, templates | 0.62 | 0.81 / 0.39 | 2.7 / not used | not used | Low | piano release |
| Vynl Wrpt Saloon (Bereal, MP3, decrackled) | 14-20, templates | 0.86 | 0.82 / 0.00 | 3.7 / not used | not used | Low | silent (upright on layer B) |
| Pno Samba FLP (Martins, MP3) | 36-42, Transkun | 0.86 | 0.82 / 0.32 | 3.6 / not used | not used | Low | piano release (two pianos) |
| Synth Wav80 (Klynik, WAV) | 21-27, templates | 0.86 | 0.91 / 0.91 | 1.3 / 1.3 | 0.8 | Medium | nothing |
| Nice PL (Lopez, WAV) | 0-6, templates | 0.14 | 0.75 / 0.70 | 3.7 / 4.7 | 2.5 | Very low against the recording; medium core against LLE | nothing |
| Klynikallin (Klynik, WAV) | 11-17, templates | 0.86 | 0.90 / 0.89 | 2.1 / 2.5 | 3.3 (share 0.86) | Low against the recording (sample layer missing) | nothing else |
| KlynikChuuch (Klynik, WAV) | 3-9, templates (organ) | 0.86 | 0.85 / - | 2.0 / - | organ 3.9 | Low (velocity) | the piano |
| EP N Da Air (Bereal, MP3) | 21-27, templates | 0.86 | 0.88 / - | 5.4 / - | synth layer 1.2 | Low (velocity) | the piano |
| AfroBean (Klynik, WAV) | 0-6, templates | 0.86 | 0.85 / - | 2.3 / - | sample and analog layers 3.2 | Low (velocity) | the piano |
| Mikes Whip Xtn (Almiron, MP3) | 6-12, templates | 0.86 | 0.82 / - | 2.8 / - | synth layer 4.7 (share 0.50) | Low (bass keys biased, section 4) | the piano |
| Hire DLOPEZ (Lopez, WAV) | 10-16, templates | 1.00 | 0.88 / - | 3.7 / - | not used | Low (sample layer missing) | the piano |
| Noirbed (Klynik, WAV) | 12-18, templates | 0.57 | 0.78 / - | 4.7 / - | not used | Low (sample layer missing) | the piano |
| Moon Slide BC (Coleman, MP3) | 8-14, templates | 0.00 | 0.68 / - | not scored | 10.5 (share 0.14) | None against the recording (notes not trustworthy with either pitch law) | the piano (at level 0 in the program) |

No stand-in was used for any sound. The ten added demos needed seven libraries that the first download did not fetch; they were read from the local factory bank v1.66 under the same file names (Royal Grand 3D XL 6.1, Velvet Grand Med 6.1, Marimba 6.1, Flute Multi_ST 4.1, Small Choir Fem oh Soft_CL 4.1, Cinematic Strings Vib_SR 4.1, SymphStr XSoft Amb_ProjectSAM 4.1). **Three are missing** and their layers are silent in every render: DLO Reverse Nord (Hire DLOPEZ), Super M Pad_CL 4.1 (Noirbed), Warm Pad 3_NLA1 CL 4.1 (Klynikallin). Each is in its bank's download and was not fetched.

Two faults of the LLE piano route, both worked around in `demo_compare.py`: an ARM undefined instruction after a sustain pedal release (CC64 is folded into note lengths), and after two events on one tick (events are spread 1 ms apart).

### 3.1 Stereo width (side over mid, dB; -120 is mono)

| Demo (programs with unison) | Recording | Core | Core `--synth-stage-unison` | LLE |
|---|---:|---:|---:|---:|
| Voyage BA | 6.9 | -120 | -9.9 | -9.3 |
| i Saw it ALL | 4.9 | -10.0 | -4.1 | -5.6 |
| Synth Wav80 | -1.2 | -2.5 | -3.5 | -1.1 |
| Nice PL | 0.8 | -3.0 | -3.0 (same audio) | 1.1 |
| Klynikallin | -3.9 | -6.8 | -6.8 (same audio) | -3.6 |
| Dirt 808 BA | 10.4 | -87.8 | -43.0 | -31.5 |

Voyage BA, i Saw it ALL and Dirt 808 BA are WAV files of one author, so a widener on those demos cannot be ruled out: the excess over the LLE is not evidence yet.

### 3.2 Switches

| Switch | Better | Worse | No change |
|---|---|---|---|
| `synth-combo-cutoff` (seven switches) | Wannabe Guit BB (colour 3.1 to 2.2 dB) | Voyage BA (2.4 to 6.1), Pluck Penta FLP (4.0 to 5.1) | the other synth programs, within 0.3 dB |
| `--synth-stage-unison` | Voyage BA, i Saw and Dirt 808 width, towards the LLE | Synth Wav80 (width away from the LLE; colour 1.3 to 1.8) | audio identical on Nice PL, Klynikallin, Pluck Penta |
| `--legacy-synth-osc-env-morph` | Pitch Saw, Moon Slide, Mikes Whip pitch (section 1.1) | Mikes Whip colour 2.8 to 4.7 (its keys were estimated with the default law) | programs without Env To Pitch not rendered |
| organ `b3-processor` with `b3-scanner` | - | KlynikChuuch (2.0 to 2.3) | McJager B, Klynikallin |
| `--firmware-all` | Klynikallin (2.1 to 1.8) | McJager B (4.3 to 5.2), KlynikChuuch (2.0 to 5.0) | no synth or piano program |

### 3.3 Release and reverb tails

The slope of the last release of each whole demo against the default core is in the tails table. It depends on the estimated last note off and pedal, so it is **low confidence** everywhere. Within 3 dB/s: Three Lead, Pure, Pluck Penta, Moon Slide, Hire. The largest gaps (Pno Samba, EP Filtro, Vynl) are piano demos whose pedal is unknown. The core also decays much faster than the recording on Nice PL (-80 against -24 dB/s) and Synth Wav80 (-19 against -6), both synth only with reverb; note ends and tail cannot be separated here.

## 4. Limits

- **Velocity and level are not validated.** All notes are played at velocity 90; fitting velocity would hide errors. Piano colour depends on it: rendering at 60 or 120 instead of 90, over the same windows, moves the 1 to 4 kHz gap or the gap above 4 kHz by up to 15 dB (Twilite -8 to +22 at 1 to 4 kHz; EP N Da Air -10.5 to +0.4 above 4 kHz; [velocity table](data/signature-bank-demos-velocity.csv)). Moon Slide routes velocity to Env To Pitch.
- MP3 is lossy (Martins, Jagerstedt, Bereal and others). The two Bereal demos are labelled decrackled. Any demo may have been mixed or widened.
- Notes are estimates. Template notes are fitted with the core's own default renders, which favours the core. A wrong pitch law moves the estimated keys: the synth bass of Mikes Whip is estimated about 6 st low, and the recording cannot then arbitrate. The ten added demos use templates only (Transkun was not reinstalled, to download nothing new).
- The LLE is not the instrument, and its FX core units run at half rate.
- Coverage: 25 of 67 demos. Not analysed: 21 with an arpeggiator or pattern, and 21 with four or more parts or a split of three (notes cannot be attributed to parts).

## 5. Reproduce

All vendor derived files (WAVs, note lists, programs, renders) stay under `.reference/`, which is ignored. With `W=.reference/sig/work`:

1. Put each bank in its own directory under `.reference/sig/`. `$W/sel.ns4b` is a stored zip of the chosen programs and the sounds they name (the seven libraries of section 3 from the factory bank), with the bundle paths (`Program/...`, `Piano/...`, `Samp Lib/...`); `$W/only.txt` lists the program paths.
2. Demo audio to `$W/<Program_name>.wav` (spaces as `_`, 48 kHz 32 bit float, ffmpeg).
3. Note lists to `$W/notes/<Program_name>[.tpl].json`, as the config names them:
   - YIN: `python tools/demo_notes.py track IN.wav OUT.json` (defaults).
   - Pitch Saw: `demo_notes.py chords` with `--segments 0.25:3.65,3.72:7.05,7.1:10.15,10.25:13.45,13.5:14.12,14.18:14.9,14.95:15.58,15.62:16.28,16.32:16.97,17.02:17.68,17.72:18.38,18.42:19.05,19.1:19.72,19.76:21.85,21.9:23.45,23.52:25.15,25.22:28.1,28.18:29.6,29.66:31.35,31.45:34.3`.
   - Transkun, then `python tools/midi_events.py IN.mid --out OUT.json`.
   - `.tpl`: `tools/template_transcribe.py templates` (preset `organ` for McJager B and KlynikChuuch, else `synth`; run without `NS4_WAVE_TABLES`), then `transcribe`.
4. Build and run:

```bash
cargo build --release --bin ns4 --bin lle_engine_run --bin lle_census_native
target/release/lle_census_native $W/sel.ns4b $W/census --only-file $W/only.txt --ticks 2000 --jobs 1 --event 100:on:60:100
export NS4_WAVE_TABLES=<OS 1.66 update>
D=docs/research/data
A="--config $D/signature-bank-demos.json --work $W --backup $W/sel.ns4b --index $W/census/index.jsonl"
uv run python tools/demo_compare.py $A --lle-dir <images> --out $D/signature-bank-demos.csv
uv run python tools/demo_compare.py $A --tails --out $D/signature-bank-demos-tails.csv
uv run python tools/demo_compare.py $A --velocities 60,90,120 --out $D/signature-bank-demos-velocity.csv \
    --only "Pure,TripVibe,Vynl Wrpt Saloon,Pno Samba FLP,EP Filtro FLP,Twilite EP,Mikes Whip Xtn,Hire DLOPEZ,EP N Da Air,Noirbed,AfroBean,KlynikChuuch"
uv run python tools/demo_compare.py $A --lle-dir <images> --only "Moon Slide BC" --note 48 --out $W/unused.csv
uv run python tools/demo_compare.py $A --lle-dir <images> --only "Mikes Whip Xtn" --note 36 --out $W/unused.csv
M=$W/note/Bank_G__Moon_Slide_BC
uv run python tools/demo_notes.py trace $D/signature-bank-demos-pitch-moon.csv lle=$M/lle/lle/Bank_G__Moon_Slide_BC.wet.wav \
    core-legacy=$M/core/Bank_G__Moon_Slide_BC/legacy-osc-env.wav core-default=$M/core/Bank_G__Moon_Slide_BC/default.wav \
    --times 0.05,0.15,0.25,0.4,0.6,0.9,1.2,1.8,2.3 --lo 40 --hi 68
K=$W/note/Bank_H__Mikes_Whip_Xtn
uv run python tools/demo_notes.py trace $D/signature-bank-demos-pitch-mikes.csv lle=$K/lle/lle/Bank_H__Mikes_Whip_Xtn.wet.wav \
    core-legacy=$K/core/Bank_H__Mikes_Whip_Xtn/legacy-osc-env.wav core-default=$K/core/Bank_H__Mikes_Whip_Xtn/default.wav \
    --times 0.05,0.15,0.25,0.4,0.6,0.9,1.2,1.8,2.3 --lo 30 --hi 60
P=$W/core/Bank_H__Pitch_Saw_FLP
uv run python tools/demo_notes.py trace $D/signature-bank-demos-pitch.csv recording=$W/Pitch_Saw_FLP.wav \
    lle=$W/lle_work/Bank_H__Pitch_Saw_FLP/lle/Bank_H__Pitch_Saw_FLP.wet.wav \
    core-legacy=$P/legacy-osc-env.wav core-default=$P/default.wav --lo 34 --hi 49
```

The LLE images are built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6.

## Implications

- The D322 default is wrong on all three programs here that exercise it. It should be rechecked in the full LLE on the other factory programs with Env To Pitch ([synth-osc-env-pitch](synth-osc-env-pitch.md) section 4) before anything changes. The same 0.5 stop is in the amp and filter chains behind `--synth-fw-adr-law` ([D210](../decisions/D210-the-oracle-scales-the-amp-attack-index-by-floorw-g-128-and.md)).
- `--synth-stage-unison` helps where the layer it covers is SuperSaw on Voyage BA and i Saw it ALL, but it is not enough for a flip argument on its own: Synth Wav80 moves 1 dB away from the LLE, and Nice PL and Klynikallin (three voice saws) are not touched by it and stay 3.3 to 3.4 dB narrow, for a reason not shown here.
- `synth-combo-cutoff` scored well against the LLE ([native-vs-lle-sweep](native-vs-lle-sweep-2026-12-23.md)); on Voyage BA the recording sides against both.
- `--firmware-all` is further from the recording than the default on both organ programs without a missing layer.
- Do not move the core organ towards the LLE at 1 to 4 kHz (rank 5) without finding why the LLE is brighter.
- No constant was tuned to any of these recordings, and none should be.

## Follow-ups

- Read the decay threshold in the running LLE after a recall, and find the ARM or DSP write that sets it (OQ99).
- Render Voyage BA in the LLE with the amp off to see whether the dark top is the filter or the half rate FX units.
- Find why Nice PL and Klynikallin are narrower in the core than in the LLE: render both without unison and without effects in each.
- Find why the LLE does not hold the pitches of Wannabe Guit BB, and is silent for the layer B upright.
- Fix or report the two piano route faults of `lle_engine_run`.
- Fetch the three missing samples with the owner's approval and rerun Hire DLOPEZ, Noirbed and Klynikallin.
