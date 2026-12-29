### D2040. The opt-in sample octave slots ramp and read as the SY chip does

- **Status:** proposed 2026-12-29 (decided when pull request 2040 is merged)
- **Decided by:** agent, from the task to port what is left of the sample behaviour against the firmware and the LLE; the merge decides.
- **Context:** `--sample-octave-slots-fw` faded a change of slot over 10 ms and started the new slot as far past its zone's start as the old one was past its own. Both were `ASSUMED` (OQ80).
- **Decision:** the ramp is the SY gain ramp (`0.004651` of the change per frame) and a silent slot reads one source frame per SY frame from note on ([synth-sample-slot-fade](../research/synth-sample-slot-fade.md)). The switch stays off by default.
- **Why:** measured on the LLE on five factory samples (`tools/sample_slot_fade_check.py`). A default needs the D22 guard, which runs only on the owner's PC.
- **Alternatives:** keep the assumed law (rejected: the LLE contradicts it); turn the switch on by default (rejected: guard not run).
- **Impact:** none by default; `render_hash` output is identical to `main`. With the switch on, a change of slot takes 4.95 ms and the new slot can start elsewhere in its recording.
