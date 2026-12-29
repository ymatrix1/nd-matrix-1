---
# ns4-tg1t
title: 'LLE parity census: bring the firmware lanes into the native core'
status: in-progress
type: epic
priority: high
created_at: 2026-12-20T13:35:06Z
updated_at: 2026-12-29T01:00:00Z
---

**Context**: [docs/research/lle-parity-census.md](docs/research/lle-parity-census.md) (2026-12-20) measures, per engine lane and FX slot, whether the LLE (the firmware's ARM and SHARC images, `crates/nord-lle`) produces audio for a held key, whether the native core is compared with it, and by how many dB and which bands they differ. Of 11 lanes run, 6 sound at the LLE host (organ B3, Vox only with the opt-in stand-ins, Farfisa, Pipe, piano on the SMP bus tap stand-in, sample layer A), 5 do not (3 synth programs, 2 sample B/C programs).

**Higher Goal**: everything the firmware does that is audible is validated against the LLE and brought into `crates/nord-core`, without a default change that lacks D22 evidence.

**Acceptance Criteria**
- [ ] Each child bean is completed or scrapped with a recorded reason.
- [x] `python tools/lle_parity_census.py run --route` plus `collect` shows every lane of the table audible at the LLE host, or names its first missing step.
- [ ] The census document and `docs/research/data/lle-parity-census.json` are re-dated after the last child lands.

**Out of Scope**: default flips (D22 needs the owner and a hardware clip), firmware bytes in the repository (D20, D128), work owned by the sessions on the LLE synth lane and the native Boxxx kick.

**Summary of Changes**: see the census note, section 6.

2026-12-25 audit: 11 of 16 children done.

2026-12-26 sweep: left: open children (y6wg, 7hud, d83b, jejc, xic0), the all-lanes census rerun and re-dating the census note and JSON (still 2026-12-20).

2026-12-26 (W1): lanes rerun on the firmware routing ([lle-parity-census](../docs/research/lle-parity-census.md)): 7 of 11 audible at the host; piano and the three sample lanes stop before it on the golden routing.

2026-12-26 (close): box 2 met: the rerun with the served stage pools shows 7 of 11 lanes audible at the host and names the first missing step of the other 4; `ns4-xic0` completed. Left: the open children (7hud, d83b, jejc, y6wg, dlyn) and re-dating the 2026-12-20 sections and JSON after the last one lands.

2026-12-26 sweep 2: the 21 child beans of the sweep are `completed` (this replaces the open child lists above); box 1 stays open for `ns4-g18t`, added on 2026-12-27. Box 3 (re-date the census note and JSON after the last child lands) also waits for `ns4-g18t`; then rerun `tools/lle_parity_census.py` (`run`, `collect`).

2026-12-27 rerun (`main` @ `df9a4ac2`): both censuses rerun and re-dated ([audio-remaining](../docs/research/audio-remaining.md) s6, [lle-parity-census](../docs/research/lle-parity-census.md), `lle-parity-census.json`): 107 of 384 inside the threshold, 37 large gaps. Box 3 stays unticked only because `ns4-pw29`, opened the same day, has not landed; rerun again after it if it changes a render.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Epic: pw29 and tlrg open, then rerun the census.
