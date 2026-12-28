---
# ns4-kc1s
title: 'The B3 key click is the firmware weight step'
status: in-progress
type: task
priority: normal
created_at: 2026-12-28T15:00:00Z
updated_at: 2026-12-28T15:00:00Z
---

## Context
The synthetic B3 key click has no counterpart in the firmware, which writes weight words at a key event. The owner asked for that to be ported (D1979).

## Done
- [x] The B3 weight path writes its weights at once at a key event; the noise burst is behind `--legacy-b3-key-click`.

## Left open
- The owner accepted the step by ear (2026-12-28) with the D22 guard not met (6.99 against 6.13).
- Linux exact golden hashes are not re-recorded.
- Without the OS update file Click Level High does nothing on this path.
- The ARM's contact delays are not ported.
