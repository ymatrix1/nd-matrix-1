---
# ns4-fid1
title: Fidelity counter in the README
status: completed
type: task
priority: normal
created_at: 2026-12-24T00:00:00Z
updated_at: 2026-12-24T00:00:00Z
---

**Context**: The README did not say how much of the emulator is confirmed. The owner asked for a counter of verified, assumed and other labels, with an evolution chart.

**Higher Goal**: A reader understands that not everything is exact yet.

**Acceptance Criteria**
- [x] README section with the factory program shares and the label counts over time.
- [x] Charts that GitHub draws from Markdown (Mermaid), no image files.
- [x] A tool that regenerates the block, with a test that the README matches the data.

**Out of Scope**: Updating the classification table of `tools/program_sweep.py` for the default flips.

**Summary of Changes**: `tools/fidelity_status.py`, `docs/research/data/fidelity-history.json`, README section.
