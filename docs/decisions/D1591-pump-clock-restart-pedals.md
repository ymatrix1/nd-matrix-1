### D1591. The PUMP clock restart counts pedal-held notes, and stays opt-in

- **Status:** proposed (decided when the pull request is merged)
- **Decided by:** agent, under the owner's rule that `ASSUMED` parts stay opt-in
- **Context:** with `MasterClockKbdSync` = 2 the ARM restarts the Master Clock word on a key. The port (`--pump-clock-kbd-restart`) counted only keys physically down. Four factory programs store 2, two of them with a synced PUMP.
- **Decision:** the port now counts a released key that the sustain pedal (CC64 64 or 127 until 0) or sostenuto holds, as the ARM does. The switch stays off by default.
- **Why:** the pedal rules are read from ARM runs ([pump-clock-boot-pools](../research/pump-clock-boot-pools.md) s4). Two cases were not run: a layer with SUSTPED off, and a key that no layer receives.
- **Alternatives:** flip it (rejected: two `ASSUMED` cases would ship in the default); keep the old rule behind the switch (rejected: it is wrong with a pedal).
- **Impact:** default renders unchanged. With the switch, a pedal-held note no longer lets the next key restart the clock.
