# Arpeggiator step selector: Random, ZigZag, Poly, KB Sync and Gate

Checked date: 2026-12-23.

## Sources

- ARM image v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`): selector `0xC01DC280`, Up/Down walk `0xC01DC17C` (Poly copy `0xC01DC744`), note routine `0xC01E81DC`.
- `tools/arm_arp_select.py` (`check`, `fields`, `gate`), `tools/arm_arp_events.py` (voice notes).
- Patched factory programs on the ARM harness. No hardware and no DSP audio.

## Question

The audit (G22) found the engine's Random, ZigZag, Poly and KB Sync behaviour unrecovered. What does the firmware play?

## 1. The selector

It takes the step number `s`, the held key count `n` (chord ascending) and the pattern object's fields. `P = n (o + 1) + min(n, e)` comes from RANGE ([arp-range-law](arp-range-law.md)). It returns pool positions. Position `i` sounds `chord[i % n] + 12 (i / n)`; a note above 120 is folded to `108 + (note - 120) % 12` (read from the listing only; not run).

`tools/arm_arp_select.py check` calls the ARM routine and the Python model in the same file on 50,720 field combinations: **0 mismatches**. VERIFIED. It does not run the Rust port; the Rust tests in `synth/arp_step_law.rs` pin the captured walks.

| Program direction | Single note (Arp), `zz(k) = (k >> 1) + 2 (k & 1)` |
|---|---|
| Up | `zz?(s) % P` |
| Down | `P - 1 - zz?(s) % P` |
| Up/Down, ZigZag off | mirrored, cycle `2P - 2` |
| Up/Down, ZigZag on | `P = 2`: `s & 1`; `P = 3`: `2 (s & 1)`; else cycle `4 (P - 3)`: `zz(r) % P`, then `P - 1 - zz(r - half) % P` |
| Random | `(byte * P) >> 8`, ZigZag ignored |

`byte = (A + B) & 0xFF` after `A = A * 0x0BB38435 + 0x3619636B` (0 becomes `0x3619636B`) and `B = B << 1`, XOR `0x1D872B41` if the old top bit was set (0 becomes `0x24CE`). `A` and `B` are globals (`0xC052B8B8`, `0xC053B608`).

The selector also has a mirrored Up/Down variant (internal direction 3). No program value reaches it: program directions 0..3 become internal 0, 1, 2, 4 (`fields`).

## 2. Poly

Poly plays a window of `n` consecutive pool positions: a moving chord inversion, not the held chord every step. The direction and ZigZag move the window start over `Q = P - n + 1` values with the rules of section 1. With `Q <= 1` the chord repeats. Voice slot `i` plays position `i + n ((offset + n - 1 - i) / n)`, so it stays on key `i % n`.

| Check | Result |
|---|---|
| Keys 48 64 79, RANGE 47, Up, polyphonic | `48 64 79`, `60 64 79`, `60 76 79`, `60 76 91`, `72 76 91`, `48 64 79` |
| Same on a Mono program | one note per step: slot 0 (`48 60 60 60 72 48`) |
| ZigZag on, directions Up, Down, Up/Down | the Poly object has `zigzag = 1`; step 1 takes offset 2 |

The manual (p.36) gives ZigZag no effect on Poly. The firmware applies it.

## 3. Walk order of wide chords

The walk follows positions, not pitch. Keys 48 64 79 with one extra note give `48 64 79 60 76 91 72`. The engine's firmware walk and RANGE pool sort by pitch (`arp_pool.rs::order_by_pitch`), so Up, Down and Up/Down differ too for chords wider than an octave.

## 4. KB Sync, Master Clock off

The selector keeps being called, with `n = 0`, while no key is held. Keys pressed again 0.4 s after release (`fields --again 0.4`, steps of 0.1 s):

| KB Sync | Before release | While released | After the new press |
|---|---|---|---|
| on | 0..3 | 4..8 | 0 at once, then 1, 2, 3 |
| off | 1..4 | 5..8 | 9 at the next grid point, then 10, 11, 12 |

The engine reset the count to 0 whenever no key was held. With Master Clock on, the harness feeds the clock position itself, so a KB Sync master reset cannot be observed.

## 5. Gate

The chord is sent once; the pattern player toggles gate floats ([gate-float-consumer](gate-float-consumer.md)). With a chord held, RANGE 0 and RANGE 127 give the same DSP messages (`gate`: 0 kinds differ). The manual calls RANGE the envelope hardness in Gate mode; no word for it was seen at program load or key down (EMPIRICAL, one program). The engine's firmware gate already ignores it. Nothing was ported.

## 6. Step numbering with a Pattern

Probe: `fields` on a patched factory program, Arp, Up, Master Clock off, chord 60 64 67, 8 steps (`A.length=6`). `A.gate=0xF0C` is `E . E E . . E E`; `0x608` is `E Q E E Q q E E`.

| Case | Firmware | Tag |
|---|---|---|
| Keys held, rests | The counter moves once per note: 1, 2, 3, ... with no gap over a rest | VERIFIED (run) |
| Keys held, `Q` ties | The tied-into step calls no selector and is not counted | VERIFIED (run) |
| Keys released, KB Sync off | The pattern keeps running: the selector is called (with no key) at its note positions only, so rests and tied-into steps still do not count | VERIFIED (run, both patterns) |
| KB Sync on, new press | Step 0, and the pattern restarts at its first step: gaps 2, 1, 3, 1, 1 for `0xF0C` | VERIFIED (run, rests pattern) |

```bash
ARGS="target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin"
SET="A.run=1 A.mode=0 A.mst_clk=0 A.rate=100 A.direction=0 A.range=0 A.pattern_on=1 A.length=6 A.gate=0xF0C"
uv run --with unicorn python tools/arm_arp_select.py fields $ARGS --program SmoothLead.ns4p --seconds 0.7 --again 0.7 --set $SET A.kb_sync=0
uv run --with unicorn python tools/arm_arp_select.py fields $ARGS --program SmoothLead.ns4p --seconds 0.7 --again 0.7 --set $SET A.kb_sync=1
# Ties (`E Q E E Q q E E`): the same run with the later A.gate winning.
uv run --with unicorn python tools/arm_arp_select.py fields $ARGS --program SmoothLead.ns4p --seconds 0.7 --again 0.7 --set $SET A.gate=0x608 A.kb_sync=0
```

Native under `--synth-arp-step-law` (`synth/tests_arp_pattern_steps.rs`) already counted played notes while keys were held. Two things differed and are fixed under the switch: a release counted every grid step (8 a cycle against 5 for `0xF0C`), and KB Sync started the pattern at its second step (`sync_reset` read one step ahead). The second also happens **without** the switch: the default still starts such a pattern at step 2 and was left alone.

In the factory bank, 15 programs run an Arp or Poly pattern; 9 have a layer the two fixes can change (1 with KB Sync on, 8 with KB Sync off and rests or ties), all only under the switch. Count, with `DIR` the extracted factory programs:

```bash
python3 -I - DIR <<'EOF'
import sys
from pathlib import Path
sys.path.insert(0, "tools")
import ns4_arp_modes as modes, ns4_arp_patterns as pats, ns4_bitscan as bs, ns4_synth_fields as sf
sync, free, used = set(), set(), set()
for path in Path(sys.argv[1]).rglob("*.ns4p"):
    bits = "".join(f"{b:08b}" for b in path.read_bytes()[sf.NS4P_SYNTH_OFFSET:])
    for base in bs.LAYER_BASES[:3]:
        block = bits[base : base + 408]
        mode, pattern = modes.decode_modes(block), pats.decode_pattern(block)
        if not (mode["run"] and mode["mode"] in (0, 1) and pattern):
            continue
        used.add(path)
        if mode["kb_sync"]:
            sync.add(path)
        elif "." in pattern["gate"] or "Q" in pattern["gate"]:
            free.add(path)
print(len(used), len(sync), len(free), len(sync | free))  # 15 1 8 9
EOF
```

## Factory census

48 arpeggiator layers in 31 programs: Arp 25, Poly 17, Gate 6. Random 2, Arp ZigZag 3, KB Sync off 46. The Poly window can only move with RANGE raw 8 and up: 7 of 17 Poly layers (3 of them Up/Down with ZigZag, 2 Random, 2 Up). The engine played the whole held chord on every step instead.

## Implications

`--synth-arp-step-law` (`synth/arp_step_law.rs`, [D1297](../decisions/D1297-arp-step-law-opt-in.md)) ports sections 1, 2 and 4 for Arp and Poly. It takes the pool size from the ARM RANGE law whether or not `--synth-arp-range-law` is set, so the RANGE panel steps, STORE and the RANGE morph use the ARM detents too (`SynthLayer::arm_range_scale`).

## Follow-ups

- Compare with a hardware recording: Poly with ZigZag, and Up with a chord wider than an octave.
- With the Master Clock on, the pattern position comes from the clock the harness feeds, so section 6 is measured with it off only.
- Default flip of the step law, which also carries the KB Sync pattern start.
- The range-law pool order (section 3) is wrong without this switch.
- Gate hardness: record hardware at two RANGE values, or find its word on a panel edit.
