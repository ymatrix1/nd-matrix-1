# The arpeggiator's late first key: the ARM routine behind the 10 ms window

- **Checked:** 2026-12-26, OS v1.66 (run and listing) and v1.68 (listing).
- **Sources (local, never committed):** `bank0_CODE.bin` and `bank0_SRAM.bin` of both versions; factory program `Smooth Lead` with the arpeggiator fields patched; `tools/arm_arp_late_key.py` on the booted ARM in the Unicorn harness.
- **Question:** pull request 1568 ports a rule seen only in the LLE: a first key up to 10 ms after a grid step still plays that step. Does the firmware do this on purpose, where, with what window, and in which modes?

## 1. Answer

Yes. It is explicit ARM code.

| Part | v1.66 | v1.68 | What it does | Status |
|---|---|---|---|---|
| Pattern listener | `0xC0123A18`, store at `0xC0123AC4` | `0xC0123B18`, `0xC0123BC4` | on every note-on step of an arpeggiator that plays notes: `[obj + 0x38] = now + 0xF0`, the step index to `[obj + 0x40]` | VERIFIED (listing, run) |
| Key add | `0xC01DCD04`, check at `0xC01DCE28` | `0xC01DCC40`, `0xC01DCD64` | on the first key of an empty chord: if `[obj + 0x38] > now`, call the step selector at once and play | VERIFIED (listing, run) |
| Selector call of that path | returns to `0xC01DCE64` | `0xC01DCDA0` | the selector of [arp-step-law](arp-step-law.md), on the step the listener last stored | VERIFIED (listing) |

- **Unit:** ticks of the 24 kHz counter `0x80001DC0`. `0xF0` = 240 ticks = **10.000 ms**, whatever the step length or tempo.
- **Edge:** the comparison is strict. A key handled 239 ticks after the step plays it, one handled at 240 does not (VERIFIED from the listing only; the runs bracket the edge between 230 and 266 ticks).
- **Start of the window:** the note-on step, not the grid in the abstract. A step that gives no note-on event (a pattern rest) does not move the deadline.
- v1.68 has the same instructions: the listener block (59 instructions), the key-add routine up to the selector call (109, four differing only in data addresses) and the branch before it show the same constant and fields.

## 2. Modes

Keys pressed at set times after a note-on step; "played" means the late selector call ran. Delays are measured from the step to the key-add routine.

| Setup | Played at 1.08, 7.08, 8.58, 9.58 ms | At 11.08, 19.08 ms | Status |
|---|---|---|---|
| Arp Up, Down, Up/Down, Random | yes | no | VERIFIED (run) |
| Arp Up, three keys in one burst | yes | no | VERIFIED (run) |
| Poly | yes | no | VERIFIED (run) |
| Arp with a Pattern (`0xF0C`, after a note step) | yes | no | VERIFIED (run) |
| KB Sync on | yes | no | VERIFIED (run) |
| Master Clock on | yes | no | VERIFIED (run, the clock position fed by the harness) |
| **Gate** | **no** | no | VERIFIED (run): `[obj + 0x30]` is 0, so no deadline is written |

For Up and Poly the run read the deadline at exactly 10.0 ms after the step, `[obj + 0x28]` = 1 in Poly, `[obj + 0x30]` = 1; in Gate `[obj + 0x30]` = 0.

### What the late step plays

| Fact | Evidence | Status |
|---|---|---|
| The step the listener last stored; the step count does not move | listing (`[obj + 0x40]` is the selector's step) | VERIFIED (listing) |
| No pattern accent and pan centre, on a step that has both (the run requires the grid step's own note to carry both) | `--check`, `pattern-colour`: the note record at `0xC01DD29C` against `0xC01E8458` | VERIFIED (run) |
| A chord pressed in one burst plays one note late, also in Poly | `--check`, `up-chord` and `poly` | VERIFIED (run) |
| KB Sync on: the late note is released within 1 ms by the restart | `--check`, `kb-sync` | VERIFIED (run) |
| Deadline 240 ticks after the step; strict | `--check`: the values at the store `0xC0123AC4`; the deadline forced 1 and 0 ticks ahead at the compare `0xC01DCE34` | VERIFIED (run) |

`--check` compares these and the modes of section 2 with `crates/nord-core/src/synth/arp_late_key.csv`, which the native test reads too. It exits 1 on a difference.

```bash
uv run --with unicorn python tools/arm_arp_late_key.py target/fw_unpacked/bank0_CODE.bin \
  target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program SmoothLead.ns4p --check
uv run --with unicorn --with capstone python tools/arm_arp_late_key.py target/fw_unpacked/bank0_CODE.bin \
  target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --program SmoothLead.ns4p
uv run --with capstone python tools/arm_xref.py dis target/fw_unpacked/bank0_CODE.bin 0xC0123A18 0xC0123B04
uv run --with capstone python tools/arm_xref.py dis target/fw_unpacked/bank0_CODE.bin 0xC01DCD04 0xC01DCFF0
```

## 3. Not determined

| Item | State |
|---|---|
| A rest step followed by a key within 10 ms | read from the listing only (no store without a note-on event); not run |
| Poly, a key added to a chord while step index 0 sounds | the key-add routine calls the selector again there (`0xC01DCFE4`, flag `[obj + 0x850]`, listing only); not run, not ported |
| KB Hold, a new chord replacing a latched one | not run; the engine empties the chord first, so the late path applies (ASSUMED) |
| Accent and pan on v1.68 | run on v1.66 only |
| The key time on hardware | the window is counted to when the ARM handles the key, after the keybed scan; that delay was not measured |
| Hardware | none available |

## 4. Default flip over the factory bank

Run 2026-12-27, factory bank v1.66, native engine before and after [D1799](../decisions/D1799-arp-late-first-key-default.md). Numbers only; no comparison with hardware or the LLE.

| Check | Result |
|---|---|
| `render_hash` | unchanged, SHA-256 `260f55192bd97c779643b0476c8170ea746257f15267ae14f16ac3a007878c70` |
| `program_sweep`, 384 programs, both modes | 0 programs with different render statistics (the sweep presses its keys at time 0, before any step, so it cannot reach the late key); panics 0 and NaN / Inf 0 before and after; default mode clipped 8 and 8, firmware mode 12 and 12 |
| Late press: the 28 programs with an Arp or Poly layer on, keys 48 55 64 72 pressed 5 ms after the fourth step, switch off against on | 25 differ; 3 do not (`Pinky Lead` and `Helium Whl` have KB Sync on; `Calling Whl`, not traced); every sample finite; master bus clamped frames only in `Unclocked Pad`, 111 off and 16 on |

The late press run used a temporary binary that is not committed: `build_engine` of `nord-tools`, `render_timeline`, step length from the first arpeggio layer.

## Implications

The native engine plays the late key by default under the step law (`synth/arp_late_key.rs`, [D1799](../decisions/D1799-arp-late-first-key-default.md); `--legacy-synth-arp-late-key` turns it off). With KB Sync on its grid stands still while no key is held, where the ARM's runs; only the note the restart cuts at once differs.

For pull request 1568 (not changed here):

| Item | Pull request 1568 | Firmware |
|---|---|---|
| Window | 10 ms | 10 ms (240 ticks), strict |
| Down, Up/Down, Random | applied, not measured | applies |
| Poly | off | applies |
| Pattern | off | applies after a note step |
| KB Sync on | off | the path runs |
| Gate | off | does not apply |

## Follow-ups

- Record a late first key on hardware.
- Run the Poly step 0 key add.
- Run the rest-step case.
