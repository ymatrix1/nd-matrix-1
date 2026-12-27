# Why Unison width differs between the native synth and the LLE

- **Checked date:** 2026-12-25 (binaries built at `e74566a8`, Rust 1.101.0, OS v1.66). `main` moved afterwards; nothing was re-measured on it.
- **Sources (local, never committed):** the OS v1.66 update (`tools/nord_os_urls.py`), its chip images and an ARM EEPROM built from them ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6). No factory bank: the programs are synthetic (section 3). Numbers: [data/synth-unison-width-probes.csv](data/synth-unison-width-probes.csv).
- **Question:** section 3.1 of [lle-parity-census](lle-parity-census.md) has 54 of 115 synth-only programs more than 10 dB apart in stereo width, 48 of them with Unison. What causes it, and do the existing opt-in switches remove it?

Tags follow `.agents/rules/provenance-in-code.md`. Every number is **EMPIRICAL**: one deterministic run per probe, width = side over mid in dB over 30 to 333 ms of one note, floored at -30 (mono). The LLE is not the instrument.

## 1. Result

Three causes, each already behind an off-by-default switch. No engine change here.

| Cause in the native default | Seen on | Width, native minus LLE | Switch |
|---|---|---|---|
| Waves played by a firmware stage ignore Unison (mono) | most ANALOG waves, for example SHAPE SINE, SYNC, MULTI, SUPER | narrower, up to the -30 floor | `--synth-stage-unison` |
| The partner voices of the other ANALOG waves start at the spread `UNISON_START_PHASES` (**ASSUMED**) | waves without a stage: PURE sine, triangle, saw and pulse, SHAPE wave 0, SHAPE SINE wave 6 and others | wider, up to 21 dB (PURE sine) | `--synth-unison-sync` |
| FM ignores Unison (mono) | FM category 0 (waves 0, 1, 3, 8 probed) | -12 dB | `--synth-fw-fm` |

WAVE sounds already match (5 probes, at most 0.8 dB).

Probes with Unison, one layer, note 60, filter off. Gap is the absolute native minus LLE width. "Flags" is `--synth-stage-unison --synth-unison-weights --synth-unison-sync`.

| Set | Probes | Default: over 10 dB, median | Flags: over 10 dB, median, max |
|---|---:|---|---|
| ANALOG waves | 54 | 46, 17.2 | 0, 0.4, 3.5 |
| Osc Ctrl turned up (includes 2 FM with `--synth-fw-fm` and 2 WAVE) | 25 | 21, 15.1 | 0, 0.3, 3.0 |
| Filter on (five types) | 18 | 15, 12.8 | 0, 0.3, 2.3 |
| Two or three layers | 5 | 1, 9.5 | 0, 2.3, 4.7 |
| Notes 36, 48, 72, 84 | 12 | 6, 9.2 | 0, 0.5, 0.8 |

For FM, the flags row alone changes nothing (four probes at -30 against -17.8). Adding `--synth-fw-fm` gives -18.1.

## 2. What is left

| Item | Numbers | State |
|---|---|---|
| `--synth-fm-unison` (copies of the placeholder FM voice) | +2.8 against LLE -17.8 | Too wide. **ASSUMED** cause: `--synth-unison-sync` covers ANALOG only, so the copies start spread. Extending it to FM was not tried |
| Three identical saw layers | -13.5 against -8.8 | Traced 2026-12-27: each layer takes its own voice channel ([synth-voice-channels](synth-voice-channels.md)); this probe was not rerun |
| SUPER waves 2 and 4 | +0.5 against -3.0 and -2.1 | Under the limit, not traced |
| SYNC wave 0, MISC wave 1 | 2.8 dB and 3.1 dB apart | Under the limit, not traced |
| The factory programs themselves | not rerun | The count of section 3.1 under the switches is **not** measured. [synth-layer-pan](synth-layer-pan.md) section 3 measured 58 to 37 (33 with `--synth-layer-pan`) over 191 programs on an earlier build, without `--synth-fw-fm` |

Making any of this the default changes the sound, so it needs the D22 guard on the owner's machine.

## 3. Method

The probe scripts were ad hoc and are **not** committed, so these numbers need the harness to be rebuilt:

1. Take the 824-byte program record that `tools/arm_store.py store` leaves in the EEPROM image and wrap it in a `CBIN` `ns4p` header (schema 313, CRC-32 from `0x2C`).
2. Convert it with `ns4 convert --to-json`, edit layer A, convert back. The converter drops fields, so keep only the bits that differ between the converted edit and the converted unedited file, applied to the original record, then refresh the checksum.
3. The default record enables only the piano section: set `global.section_enable_i` to 1 (synth). Set `waveform` and `wave_id` to agree with the category and wave, or the converter writes another wave.
4. LLE: `lle_full_census.run_oracle`, `dry` variant, engine `synth`. Native: `ns4 render-patch --note 60 --velocity 100 --frames 19200 --hold 16000` with `NS4_WAVE_TABLES` set to the OS container.

Probe names in the CSV: `an_<category>_<wave>_u<unison>`, `fm_`, `wa_` (WAVE), `oc_` (Osc Ctrl 0.6), `f_<filter>_<Hz>_<category>_<wave>`, `m_<n>` (layers), `n<note>_<category>_<wave>_<unison>`.

`m_0` is two PURE saws; `m_1` three; `m_2` SHAPE SINE 0 plus a saw without Unison; `m_3` a saw plus pulse (Unison 1) and sine (no Unison); `m_4` SUB OSC 0 plus MULTI 0 (Unison 2).

## Implications

- The width gap needs no new port for ANALOG and WAVE: it needs a default decision on `--synth-stage-unison`, `--synth-unison-sync` and `--synth-fw-fm`.

## Follow-ups

- Rerun the synth census with the four switches to count what is left.
- Try the ANALOG start phase rule on `--synth-fm-unison`, or retire that switch in favour of `--synth-fw-fm`.
