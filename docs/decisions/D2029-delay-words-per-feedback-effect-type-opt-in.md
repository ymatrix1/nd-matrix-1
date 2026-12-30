### D2029. The delay words that follow the feedback effect type are an opt-in

- **Status:** proposed 2026-12-29 (decided when pull request 2029 is merged)
- **Decided by:** agent, from the task to port what is left of the effects against the firmware; the merge decides.
- **Context:** `kDlyFbFxType` also writes words of the delay itself: the `kDlyFbkFilt` all-pass poles for `ENS`, `CHOR` and the `SPACE` variation, and the left line's feedback for `FLAM`. The effect stages were ported without them.
- **Decision:** `FirmwareFx::delay_fb_type_words` (`--fx-delay-fb-type-words`), off by default and not in `ALL` ([fx-delay-fb-type-words](../research/fx-delay-fb-type-words.md)).
- **Why:** The words are what the booted ARM writes (all-pass words within 1.2e-7). A default needs the D22 guard, which runs only on the owner's PC.
- **Alternatives:** on by default now (rejected: guard not run); fold it into the `delay_fb_*` effect switches (rejected: their defaults would change).
- **Impact:** none by default; `render_hash` is not touched by an off switch.
