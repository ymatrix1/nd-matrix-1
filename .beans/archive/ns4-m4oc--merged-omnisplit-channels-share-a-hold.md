---
# ns4-m4oc
title: 'OmniSplit: a key held by several merged channels lasts until all release it'
status: completed
type: bug
created_at: 2027-01-01T00:00:00Z
updated_at: 2027-01-01T00:00:00Z
---

## Context
Follow-up of PR 2143 (issue 2128). The plugin's default `OmniSplit` mode moves every channel nothing listens to onto the Global channel. Since D2143 drops a repeated Note On, the same pitch from two of those channels is one hold and the first Note Off cuts it.

## Higher Goal
Two DAW tracks, layered clips or an MPE controller can overlap one pitch without cutting each other.

## Acceptance Criteria
- [x] A merged key sounds until every source channel has released it.
- [x] A lost Note Off followed by a press and release on the same channel still stops the note.
- [x] One channel behaves as the firmware (docs/research/repeated-note-on.md).
- [x] No allocation or lock on the audio path.
- [x] Spec and D2143 updated; sibling cases checked.

## Out of Scope
Firmware behaviour with two channels (not tested). Merged pedals and controllers (sibling bean).

## Summary of Changes
`handle_merged_midi` takes the source channel; the engine keeps a fixed `[[u16; 128]; 16]` of sources per held key. The plugin's `OmniSplit` passes the host channel. Siblings: sustain, sostenuto, soft pedal, pitch bend, aftertouch, mod wheel, All Notes Off and All Sound Off are unchanged (ns4-w8pd); Choke already skips a held key (`damp_top_key`); `MultitimbralPerLayer` and the standalone app merge no channel; the LLE bridge gets the raw channel.

Review fix: a wildcard-channel (255) Note Off or Choke releases every source, also in `MultitimbralPerLayer`, where a Choke on channels 7 to 16 now clears the engine hold too.
