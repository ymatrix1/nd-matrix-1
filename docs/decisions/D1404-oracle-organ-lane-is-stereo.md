### D1404. The oracle's organ lane is stereo

- **Status:** accepted
- **Decided by:** agent, from the oracle check the coordinating session asked for; supersedes the word choice of D1327a
- **Context:** D1327a took words 0 and 2 of each tone pass as four consecutive samples. The words are two stereo samples (`L, R, L, R`): word 0 reaches the left output, word 1 the right one. With D1327a the second left sample went to the right output, so rotary programs were near mono.
- **Decision:** `nord_lle::fw_route::organ` takes words 0 and 1 of the older pass, then of the newer one ([lle-fx-routing](../research/lle-fx-routing.md) s9).
- **Why:** It keeps both channels and takes every second sample, the step the voice buses already use (D1317). It applies to the routing itself, with no switch: the old copy is a harness fault.
- **Alternatives:** Copy the newest pass unchanged (the images D1327a removed come back). A filtered 2:1 step (the hardware's filter is not identified).
- **Impact:** Organ renders of the LLE through the firmware routing change, above all in stereo width. Organ census numbers re-measured. No product code and no `render_hash`. Limitation: the unfiltered 2:1 step (ASSUMED) folds organ content above 10,850.6 Hz back below it, so the oracle is not a reference up there.
