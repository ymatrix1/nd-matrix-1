### D2024. The Pipe key click burst can be switched off, opt-in

- **Status:** proposed 2026-12-29
- **Decided by:** the owner at merge.
- **Context:** Pipe layers play the synthetic noise burst that [D1979](D1979-the-b3-key-click-is-the-firmware-weight-step.md) removed from the B3 weight path ([pipe-key-click](../research/pipe-key-click.md)).
- **Decision:** `--pipe-key-click off` drops it on Pipe layers that play the firmware bank. Default on.
- **Why:** It changes the sound, the Pipe evidence is one ARM capture, and the D22 guard was not run.
- **Alternatives:** Default off (not validated). `--organ-key-click off` (also removes the B3 weight step).
- **Impact:** No change to any default render.
