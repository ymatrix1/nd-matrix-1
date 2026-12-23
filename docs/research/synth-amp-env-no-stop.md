# The amp envelope of a played note has no 0.5 stop

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** main output of `lle_engine_run` (firmware routing, effects off) for one PURE Square program with the filter off, Unison off, amp Attack knob 0, Decay knob 57 (shown as 915 ms), key 56 held for the whole run; `ns4 render-patch` of the same file.
- **Question:** audit gap G09 ([synth-fast-engine-audit](synth-fast-engine-audit.md)): the ORG core 2 oracle stops a decay at 0.5 ([synth-env-law](synth-env-law.md) s3). Does the audible amp stop there?

## Findings

Fundamental in dB relative to 10 ms after the onset (50 ms Hann window).

| Held for | 0.3 s | 0.6 s | 0.9 s | 1.2 s | 1.5 s | 2.0 s |
|---|---:|---:|---:|---:|---:|---:|
| LLE | -11.1 | -26.2 | -31.3 | -42.6 | -51.4 | -72.3 |
| native `--synth-settled-rates` | -11.6 | -24.9 | -30.9 | -44.1 | -55.2 | -83.3 |
| native default | -14.2 | -28.9 | -33.5 | -48.9 | -55.7 | -80.9 |

- **No stop (VERIFIED, run):** the note keeps falling to -72 dB and below. A 0.5 stop would hold it at -6 dB.
- The settled rate tables follow the LLE within 1.5 dB down to -44 dB, and fall faster below that.
- The engine already has no stop on the amp (`sustain_level` 0 for a finite Decay, D1153), so nothing changes.

Command: `lle_engine_run` with the options of [synth-filter-env-floor](synth-filter-env-floor.md), `--note-on 1500:56:100 --note-off 70000:56 --ticks 61500`, `--wav out.wav` and no probe.

## Implications

- G09 needs no engine change.
- The rate tables matter here: that is the `--synth-settled-rates` question (D237).

## Follow-ups

- Not done: a hardware recording of a long held note with a finite Decay; other Decay knobs.
