---
# ns4-xic0
title: 'LLE FX stage install: find the ARM event that starts the pump so every host carries the program FX'
status: in-progress
type: task
priority: high
created_at: 2026-12-20T13:35:07Z
updated_at: 2026-12-26T09:00:00Z
parent: ns4-tg1t
---

**Context**: Census rows organ_vox plain (host silent) and every organ row: the ARM writes no FX stage record on its own (lle-fx-stage-install: 0 of 2,765 posts to core 2, 1 of 3,506 to core 1), so the host is the lane times a flat 0.151 and Vox is digital silence at the host while its lane peaks at 0.0778. With the opt-in route (NS4_LLE_FX_INSTALL=1000,25, NS4_LLE_CORE_ALIAS=pno1:pno2, NS4_LLE_STRIP_TX=pno2:c0000:fx1:2, NS4_LLE_FIR_ACCEL=1) every organ host is audible and 8 to 16 dB closer to the native render. The program's amp, Mod 1/2, delay, compressor, EQ and reverb are therefore absent from every LLE host number.

**Higher Goal**: The LLE host buffer carries the program's FX chain without stand-ins, so FX slot parity can be measured through the engine and not only against the standalone oracle.

**Acceptance Criteria**
- [x] Find the ARM event that starts the install pump 0xC021EEA0 on the real unit (recall, program change and key do not start it) and send it in the harness, or record why the harness cannot.
- [ ] organ_vox plain host_audible true without NS4_LLE_FX_INSTALL.
- [ ] Re-run the census; plain and route rows agree within 1 dB on the lane.

**Out of Scope**: FX Core 2 input (ns4-b1e0), reverb line lengths.

**Summary of Changes** (partial, 2026-12-24, [lle-fx-pump-start](../docs/research/lle-fx-pump-start.md)):
- No event to send: the ARM starts the pump itself (program change and edit, not a key). The install stops at the empty slot pools; `NS4_LLE_BOOT_POOLS=1` fills them. Test `crates/nord-lle/tests/fx_pump_self_start.rs`.
- Box 2 not met: Vox J3 plain stays silent at the host even with stages installed (also with `NS4_LLE_FX_INSTALL`). It is the routing gap: the opt-in firmware route makes it audible (-38.8 dBFS, -33.3 with served pools). Meeting the box needs a default change.
- Box 3 not run: the census was not re-run.

## 2026-12-23
Related evidence, no box ticked: `NS4_LLE_BOOT_POOLS=1` (D312, D349) lets the firmware pump install the PNO core 1 chain without `NS4_LLE_FX_INSTALL`; under opt-in `--fx-routing firmware` (D482) Vintage Vox J3 is audible at the host with no `NS4_LLE_FX_INSTALL` in the documented command (peak 0.0106, [lle-fx-routing](../docs/research/lle-fx-routing.md) s3, s4). The default route is still silent, the FX-core install start is not found, and the census was not re-run.

2026-12-25 audit: Vox is silent without the opt-in route; census not re-run.

## 2026-12-25
[lle-piano-to-rotary](../docs/research/lle-piano-to-rotary.md) s3: the census host (`lle_engine_run --fx-reverb --fx-routing firmware`) already carries the program FX, Vox J3 peak -34.1 dBFS. `lle_golden` (#1529, merged) makes Vox audible with `NS4_LLE_FW_ROUTING=1` (-38.9 dBFS, -39.6 with `NS4_LLE_BOOT_POOLS=1`), silent without it. Box 2 is met under that opt-in; it stays unticked because the plain (default) host is unchanged. Box 3 needs `tools/lle_parity_census.py` to run with that variable.

2026-12-26 (W1): parity lanes rerun with `NS4_LLE_FW_ROUTING=1` ([lle-parity-census](../docs/research/lle-parity-census.md) "Rerun of 2026-12-26"): organ Vox is audible at the host (-38.8 dBFS) without `NS4_LLE_FX_INSTALL`. Boxes 2 and 3 stay unticked: the plain default is unchanged and no `--route` rows were run.
