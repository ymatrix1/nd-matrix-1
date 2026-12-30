# The census lost every voice of the synth cores it did not load

- **Checked:** 2026-12-29 (`main` @ `abb9d22e`, OS v1.66, release build)
- **Sources (local, never committed):** v1.66 images, factory backup `RevK v1.66`, `tools/lle_parity_census.py`, `lle_golden`. Read: [lle-fx-routing](lle-fx-routing.md) s5 (D1106), [lle-parity-census](lle-parity-census.md) rerun of 2026-12-27.
- **Question:** why do the three sample lanes stop before the host in the census, when the same sample layers are audible on `lle_engine_run` ([sample-layers-bc-lle-vs-core](sample-layers-bc-lle-vs-core.md) s8)?

## Answer

Under the firmware routing the SY frame goes only to the three synth voice cores (PNO core 2, ORG core 1, ORG core 2; D1106). The golden `sy-key` scenario loads none of them and `pno-key` loads only PNO core 2. The routed engine drops the links of chips that are not loaded, so those voices had no destination. This is a harness fault. No engine or native fault is involved.

## Measured

`lle_golden --ticks 12000` under the census `plain` environment, host peak, without and with the synth cores. **EMPIRICAL**, one deterministic run each.

| Lane | Scenario | Without | With |
|---|---|---|---|
| sample A, B, B+C | `sy-key` | silent | driven (-19.6, -33.1, -30.2 dBFS) |
| synth Dance Lead (unison 3) | `pno-key` | -29.9 dBFS | -29.7 dBFS |
| synth Smooth Lead, Boxxx | `pno-key` | driven | same digest (checked for the two programs) |
| organ B3, Vox, Farfisa, Pipe | `pno-key` | driven | same census row |

## Change

- `lle_golden --synth-cores` adds the missing synth cores to each scenario. Default off, so the pinned scenarios and fingerprints are unchanged.
- `tools/lle_parity_census.py` passes it for `plain` runs on the firmware routing, except `smp-key` (no SY or synth voice).

Siblings searched: every census lane (table above). `org-key` and `fx-chain` also leave synth cores out; they are golden pins, not census lanes, and the flag covers them when wanted.

## Implications

- The "sample B and B+C sound nowhere" rows of the census are closed. The `sy` tap of those two still reads silent: it reads the first voice pair only, and their voices sit in a later slot ([lle-fx-routing](lle-fx-routing.md) s5).
- The sample rows bind one stand-in sample to every layer, so their dB values are not level parity.

## Follow-ups

1. Bind each program's own `.nsmp4` in the census sample lanes, so their level rows mean something.
