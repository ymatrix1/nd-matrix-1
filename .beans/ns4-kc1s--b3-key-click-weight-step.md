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
- [x] Exact golden hashes of `engine`, `organ` and the whole file recorded on Linux x86_64 release (v1.66 update file).

## Left open
- The owner liked the step by ear (2026-12-28). The D22 guard is not met (6.99 against 6.13, worse), and an approval given with those numbers in view is still needed (D1979 is proposed).
- Without the OS update file Click Level High does nothing on this path.
- The ARM's contact delays are not ported.
