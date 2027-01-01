### D2024. The Pipe key click burst can be switched off, opt-in

- **Status:** proposed 2026-12-29
- **Decided by:** the owner at merge.
- **Context:** Pipe layers play a synthetic noise burst with no firmware counterpart; [D1979](D1979-the-b3-key-click-is-the-firmware-weight-step.md) drops it on the B3 weight path, also opt-in (`--b3-weight-step on`), ([pipe-key-click](../research/pipe-key-click.md)).
- **Decision:** `--pipe-key-click off` drops it on Pipe layers that play the firmware bank. Default on.
- **Why:** It changes the sound, the Pipe evidence is one ARM capture, and the D22 guard was not run.
- **Alternatives:** Default off (not validated). `--organ-key-click off` (also silences the B3 key click).
- **Impact:** No change to any default render.
