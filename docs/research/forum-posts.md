# Nord User Forum posts this project uses

- **Checked:** 2026-12-24.
- **Sources:** the `norduserforum.com` links already in `docs/` and `crates/` on `main` (`6d5b83922`), six links supplied by the owner, and one web search per post for "Solid ground", "Too young" and "Hungry like the wolf". No post was opened: the forum refuses automated fetching.
- **Question:** which forum posts does the project rely on, what does each give us, and which file uses it?

Links only: no usernames, post text or attachments.

## Posts with a link

| Link | Subject | What it gives us | Used by |
|---|---|---|---|
| <https://www.norduserforum.com/viewtopic.php?t=26511> | "Pedal Noise is Gone!" (April 2025) | A Stage 3 `Piano Pedal` partition, and how one owner got a pedal noise file | [piano-pedal-noise-resonance](piano-pedal-noise-resonance.md) |
| <https://www.norduserforum.com/viewtopic.php?t=25610> | Stage 4 arpeggiator patterns (search snippet only) | A report that the factory arpeggio patterns cannot be edited | [synth-arp-patterns](synth-arp-patterns.md) |
| <https://www.norduserforum.com/viewtopic.php?p=183703> | "Stage 4 Organ Programs?" (title from a search result) | The B3 Sound menu labels, names only | [midi-and-control](../specs/midi-and-control.md), `crates/nord-panel/src/menus/sound.rs` |
| <https://www.norduserforum.com/viewtopic.php?p=183867#p183867> | Not stated. Supplied by the owner on 2026-12-24; the link carried a search highlight for "reverb" | Not read. Recording not stated | none yet |
| <https://www.norduserforum.com/nord-stage-4-programs-ns4p-files-f33/ns4-organ-presets-t23897.html> | "NS4 organ presets" (from a search result; the site refused the fetch with 403) | Not read. A search summary mentions MP3 audio and programs, percussion included. Unverified candidate for single-note B3 and percussion | [orchestration-notes-2026-12](orchestration-notes-2026-12.md) s5 |

## Recording posts

The owner identified all four on 2026-12-24. Add a link only when the page is confirmed to be that post.

| Program | Link | What it gives us | Used by |
|---|---|---|---|
| "Solid ground" | <https://www.norduserforum.com/viewtopic.php?p=187911#p187911> (owner, 2026-12-24) | A hardware recording with its program: envelope rates, Filter Drive, reverb tail | [synth-pluck-hardware-vs-lle-drive-envelope](synth-pluck-hardware-vs-lle-drive-envelope.md), [reverb-tail-bands](reverb-tail-bands.md) |
| "Too young" | <https://www.norduserforum.com/viewtopic.php?p=188051#p188051> (owner, 2026-12-24) | A hardware recording with its program: sample pad brightness and vibrato, reverb tail | [forum-recordings-hardware-vs-models](forum-recordings-hardware-vs-models.md), [reverb-tail-bands](reverb-tail-bands.md) |
| "Hungry like the wolf" | <https://www.norduserforum.com/viewtopic.php?p=184241> and <https://www.norduserforum.com/viewtopic.php?p=181588> (owner, 2026-12-24) | A hardware recording with its program: arpeggio rhythm, step envelope, held keys | [forum-recordings-hardware-vs-models](forum-recordings-hardware-vs-models.md); [synth-adr-sustain-consumer](synth-adr-sustain-consumer.md) s6 and `synth/tests_envelope.rs` use a recording with the same tempo, step and amp knobs (inferred, they do not name it) |
| "wanna dance" | <https://www.norduserforum.com/viewtopic.php?p=187131#p187131> (owner, 2026-12-24) | Not read. The owner supplied its program and recording: a three-zone program, bass and brass brightness, vibrato rate | [forum-wanna-dance-hardware-vs-models](forum-wanna-dance-hardware-vs-models.md) |

## Implications

- `p=183867` may or may not be a recording post. Nothing here assigns it.
- [synth-scale-source-hunt](synth-scale-source-hunt.md) names four more threads by title, with no link.

## Follow-ups

- Fill the subject of the unassigned owner link.
