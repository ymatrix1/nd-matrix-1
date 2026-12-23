### D1389. The PUMP clock restarts on a key when MasterClockKbdSync is 2, behind an opt-in switch

- **Status:** accepted
- **Decided by:** Claude (session FX validation), on the orchestrator's request to port it
- **Context:** The ARM restarts the Master Clock position word on the first key after all keys were released when the stored setting is 2 ([pump-clock-boot-pools](../research/pump-clock-boot-pools.md)). The engine never did.
- **Decision:** `FirmwareFx::pump_clock_kbd_restart` (`--pump-clock-kbd-restart`), off in every preset. With `pump_clock_law`, all seven chains zero their word on that key. The stored value is read and carried with the program state.
- **Why:** The rule is measured in the LLE with the value patched to 0, 1 and 2. The default flips belong to one writer, the flips session.
- **Alternatives:** On by default (flips are not decided here); one shared word in the engine (larger change to the chain, same result); restart the arpeggiator too (not measured).
- **Impact:** `engine/clock_sync.rs`, `cbin/presets.rs`, `fx/firmware_fx.rs`, [effects-and-routing](../specs/effects-and-routing.md). Default render unchanged. ASSUMED: only keys physically held count, and a key no layer receives does not. The restart also never fires where the engine does not see the keys: the plugin's `MultitimbralPerLayer` route calls the layers on channels 1 to 7 directly, and a note-off that never arrives (there is no All Notes Off arm) leaves a key counted as held.
