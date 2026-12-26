### D1482. An ARM0 handler stuck on the frozen tick word is resumed with the word counting

- **Status:** proposed.
- **Decided by:** fix task for the piano note-off fault; open for the owner, since it changes the model default that D425 left opt-in.
- **Context:** `lle_engine_run --library` failed with `irq_unfinished` at a piano note-off (OS v1.66, `Spin EP Whl`, `Spin Wurly II`). The handler waits on the tick word, frozen inside injected interrupts (D425). Before #1466 the run exited 0 with the kernel stuck at level 2 and later events dropped.
- **Decision:** A handler that uses up its cap on the frozen word continues with the word counting 1 per read (ASSUMED). `irq_time_resumed` counts it and `Arm0::tick` warns with the total. A handler that still does not return is `irq_unfinished`, an error.
- **Why:** Handlers that return within the cap run exactly as before (digests identical without a library and with a held piano note). The runs that change were broken.
- **Alternatives:** `irq_tick_step = 1` at the piano bind, as the sample bind does (lowers the held note of `Spin EP Whl` by about 8 dB); tolerate the counter with a warning (hides a dead kernel); leave it to `--irq-tick-step` (every piano run with a note-off fails by default).
- **Impact:** `nord-arm/machine/boot.rs`, `mod.rs`, snapshot testkit; `nord-lle/src/arm_faults.rs`; [arm0-runtime](../specs/arm0-runtime.md). Test: `a_handler_waiting_on_the_frozen_tick_word_is_resumed_with_time_running`.
