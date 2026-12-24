### D1327a. The oracle's firmware routing copies both tone passes of the organ lane

- **Status:** superseded by [D1404](D1404-oracle-organ-lane-is-stereo.md) (which words are copied)
- **Decided by:** task brief (LLE as oracle), after the coordinating session asked to confirm the oracle before attributing the gap to the port
- **Context:** `--fx-routing firmware` copied only the newest transmit half before each FX pass. Two organ passes run per FX pass, so half of the organ samples were lost and the rest played twice, which put images at `10,850.6 Hz +- f` and dulled the treble of every organ oracle render ([lle-fx-routing](../research/lle-fx-routing.md) s9).
- **Decision:** The copy takes samples 0 and 2 of both passes for the four organ words (`nord_lle::fw_route::organ`). It applies to the routing itself, with no switch.
- **Why:** The two passes form one continuous stream with no images, and the old copy is a harness artefact, not a firmware behaviour. It changes the oracle only: no product code and no `render_hash`.
- **Alternatives:** Keep the old copy and ignore the treble (the census would blame the port for the harness). A switch for the old behaviour (two oracles to keep, and nothing needs the wrong one).
- **Impact:** Organ renders of the LLE made through the firmware routing change, above all above 3 kHz. Earlier organ scores against the LLE are not comparable with new ones.
