### D2099. The level law of the sample map is opt-in

- **Status:** proposed
- **Decided by:** agent, from the open item of bean `ns4-slvl`; the merge decides.
- **Context:** The LLE takes the level of a sample note from the map header gain times the gain of the sounding key; the engine applies the stroke's dB word instead ([sample-map-gain](../research/sample-map-gain.md)).
- **Decision:** `--sample-map-gain` plays the map law. The default keeps the stroke gain.
- **Why:** The law is `VERIFIED`, but alone it leaves the factory sample programs about 6 dB above the LLE: the sample path misses an attenuation that is not identified. D2026 condition 5 is not met, and a constant fitted to the census would not be a firmware finding.
- **Alternatives:** Flip the law with a fitted -6 dB (rejected: fitted, and the remaining spread is as large as before). Record the finding without a port (rejected: the next step needs the switch).
- **Impact:** Default audio unchanged (`render_hash` output identical to `main`). The flip waits for the sample path's absolute level.
