### D1905. The LLE host step can filter before it halves the rate, opt-in

- **Status:** proposed
- **Decided by:** the session agent, under the task to trace the census gaps (`ns4-g18t`). No default changes.
- **Context:** at the firmware FX pass rate the FX core makes 4 frames at `2F` a pass and the harness keeps every second one, unfiltered. Content above `F / 2` folds into the audio band. For the LP+HP stage on white noise that fills a notch with a flat -12 dB ([lle-output-alias](../research/lle-output-alias.md)).
- **Decision:** `NS4_LLE_OUTPUT_AA=1` low passes the 4 frames before the step. Off by default.
- **Why:** VERIFIED that the stage output carries the notch. EMPIRICAL that dropping frames alone removes it. The filter is ASSUMED: it stands for the band limit of a capture, and no capture confirms the instrument's output rate.
- **Alternatives:** default on (moves every existing LLE digest, pin and census number at once); write the host file at `2F` (changes every reader of the file); leave it and mark programs as oracle-limited (hides a gap the switch can measure).
- **Impact:** LLE renders change only with the switch. No native render changes.
