### D1945. Start the app without the synthetic B3 key click

- **Status:** rejected 2026-12-28.
- **Decided by:** repo owner.
- **Context:** PR #1945 proposed that the standalone app start the B3 model without the synthetic key click (the 2.5 ms noise burst of `organ/keyclick.rs`), after a program loaded in v0.1.19 had a click far above anything in a hardware recording of it. The engine, the renderers and the plugin would have kept it on. D345 (accepted) says to change no default and lists dropping the click by default as rejected.
- **Decision:** The app does not start with the B3 click off. The owner (translated from Portuguese): "The B3 click must not be off by default. We will port the firmware click in place of the current one, in a separate PR; in #1945 keep only the file loading fix."
- **Why:** The owner wants the current click replaced by the firmware's click, not switched off.
- **Alternatives:** The proposal itself (start the app with the burst off, `--organ-key-click on` to bring it back): rejected by this decision.
- **Impact:** PR #1945 changes no sound default and no click code. D345 stands. The firmware click port is not part of PR #1945 and has not been done there.
