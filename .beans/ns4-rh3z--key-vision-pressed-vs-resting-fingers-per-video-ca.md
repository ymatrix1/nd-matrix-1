---
# ns4-rh3z
title: 'Key vision: pressed vs resting fingers, per-video calibration, MIDI-validated note detection'
status: in-progress
type: task
created_at: 2026-11-12T01:57:09Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-trkb
---

## Context
tools/key_vision.py finds fingertips over keys (candidate set, +-1 key, geometry measured by eye on one frame). tools/audio_notes.py is validated only on synthetic tones.

## Acceptance Criteria
- [x] Auto-calibrate keyboard edges per video
- [ ] Distinguish pressed from resting fingers (key shadow/brightness change)
- [x] Validate note detection on a recording with known MIDI (render emulator, transcribe, compare)

## Out of Scope
Velocity estimation.

2026-12-26 sweep: left: criteria 2 and 3. The brightness press cue was negative ([video-key-detector](../docs/research/video-key-detector.md) s3) and `key_edge.py` stays offline (D1136); no known-MIDI validation of `audio_notes.py` on an emulator render is recorded.

2026-12-26: criterion 3 met with `tools/note_check.py` (B3 renders of known MIDI): recall 0.905 and precision 0.792 at 8'+4'+2', poor on 8' only and unusable with 16' ([video-key-detector](../docs/research/video-key-detector.md), last section). A local-peak guard in `audio_notes.py` removed most false semitones. Left: criterion 2 (press cue, needs video).

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner's PC, DAW or private files.** Pressed against resting finger cue needs the local video clips.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Pressed vs resting finger cue needs the video clips.
