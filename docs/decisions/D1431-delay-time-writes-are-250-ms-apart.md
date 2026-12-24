### D1431. A new delay time is held for the ARM's 250 ms write spacing

- **Status:** accepted
- **Decided by:** agent (WP4, follow-up asked by the orchestrator session)
- **Context:** [D1425](D1425-delay-time-change-restarts-the-fade.md) restarted the fade on any change and did not measure the ARM's rate limit. The caller of the time method writes only when more than 5,999 ticks of the 24 kHz timer have passed since the last write; an earlier change arms a 250 ms retry from itself and later changes are not looked at until it expires ([fx-delay-pru](../research/fx-delay-pru.md) s5).
- **Decision:** With `--fx-delay-time-fade` a time changed 250 ms or more after the last write fades at once; an earlier change fades 250 ms after the change, to the time of that moment.
- **Why:** The fade lasts 50 ms, so the instrument never changes a time during a fade. Restarting stepped the tap in a way the instrument cannot.
- **Alternatives:** Restart (D1425): not reachable from the ARM. Wait only for the fade to end (the first reading): lets changes through five times as often as the ARM does.
- **Impact:** Only renders with the switch and a second change within 250 ms differ. ASSUMED: a Master Clock tap is limited too.
