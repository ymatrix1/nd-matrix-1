### D1922. The Piano bay flashes a missing type and dims Dyno on non-electric types

- **Status:** accepted 2026-12-27.
- **Decided by:** the agent, under bean `ns4-pn5a`.
- **Context:** manual v1.6X p.24 and p.26: the TYPE LED flashes when the referenced piano is absent, and the Dyno timbres belong to electric pianos. The bay showed neither.
- **Decision:** the chip of the missing model's type flashes (half period 0.25 s, ASSUMED) until a piano loads on that layer. Dyno 1 and 2 are dimmed unless the type is Electric or the value is already set. The engine is unchanged. Changes are limited to the Modern UI.
- **Why:** both are panel behaviours. Keeping a stored Dyno value lit and applied leaves every program sounding as before.
- **Alternatives:** hide the Dyno chips (rejected: the row would reflow when the type changes); ignore a stored Dyno value in the engine (rejected: a sound change with no firmware check); a text badge instead of a flash (rejected: not what the manual describes).
- **Impact:** a Dyno timbre can no longer be picked on a Grand, Upright, Clav, Digital or Misc piano from the Modern UI. The plugin host parameter still accepts it.
