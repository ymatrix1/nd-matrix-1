### D1529. `lle_golden` takes the firmware FX routing as an opt-in

- **Status:** accepted.
- **Decided by:** research task.
- **Context:** `lle_golden` wires the FX cores with `default_routes`, which delivers no synth voice, so its synth programs are silent unless the unity gain tap (D390) is on. `lle_engine_run` has the descriptor routing (D482, D1106).
- **Decision:** `NS4_LLE_FW_ROUTING` makes the golden run use `fw_route` for the FX input. Default off. The tap and the routing together are refused. The bus replays are skipped under it.
- **Why:** The routed synth passes the firmware's own output stage and strip buses, so the golden path and the runner give the same samples (`docs/research/lle-fx-routing.md` s11). An environment variable keeps every default pin, as the other golden options do.
- **Alternatives:** Routing by default (rejected: it changes every pinned digest, and flips are a separate decision). Teaching the bus replays the pass hook (not done: they exist to prove the speed tiers of the default wiring). Fixing the tap gain (rejected: the tap still skips the strip and FX path).
- **Impact:** `golden::fw_routing`, `World::fw_plan`, `golden::tap::Tap` forwards `port_frames`, `set_unit_port` and `detach_input`. `tools/lle_program_census.py --tap` is unchanged.
