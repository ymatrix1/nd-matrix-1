# Arpeggiator and Gate mode under KB Hold and Layer Scene II

Checked date: 2026-12-23.

## Sources

- ARM images v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`), booted with a patched factory program.
- `tools/arm_arp_hold_scene.py`: keys on the keybed link, the KB Hold and Layer Scene II panel buttons, key words and gate floats sent to the DSP.
- Factory programs `Smooth Lead` (scene II turns the Synth section off) and `Sidechain Whl II` (scene II swaps layer A for B and C).
- ARM execution only. No hardware and no DSP audio.

## Question

Does the firmware treat a running arpeggio or Gate chord differently from the native engine under KB Hold, across a Layer Scene switch, or (Gate mode) by retriggering the chord? (OQ32, [arp-gate-flag-trace](arp-gate-flag-trace.md) follow-ups.)

## Result: no difference found, nothing ported

| Case | Firmware | Native engine (`engine/tests_arp_scene.rs`) | Tag |
|---|---|---|---|
| Hold: every key released | The chord keeps playing | same | VERIFIED (run) |
| Hold: a new key after a full release | Replaces the chord | same (`synth/perf.rs::on_key_down`) | VERIFIED (run) |
| Hold: partial release, then another key | The released key stays in the chord | same | VERIFIED (run) |
| Hold button off while some keys are down | Only the keys still down remain | same | VERIFIED (run) |
| Hold button on while keys are down | The chord latches at release | same | VERIFIED (run) |
| Scene II turns the playing layer off | It keeps its chord and keeps sending notes; a new key is not added | same | VERIFIED (run) |
| Keys released while the layer is off (Hold off) | The arpeggio stops | same | VERIFIED (run) |
| Scene II turns another layer on | It does not pick up keys already down or latched; it takes new keys | same | VERIFIED (run) |
| Gate mode: Hold, scene switches | The chord is sent once and never again; the gate floats keep toggling, open 0.67 of a step | same (`tick_gate`) | VERIFIED (run) |
| Arpeggio gate length under Hold and across scenes | 0.66 to 0.67 of a step | 2/3 (D168) | VERIFIED (run) |
| KB Sync with a latched chord, then a new key | The step index restarts at 0 | same | VERIFIED (run, selector calls) |

- **A switched-off layer stays audible.** At the Scene II press the ARM sends no layer gain (FX core rows) and no mute for a Synth layer: against the same run without the press, the only extra messages are per-layer words at `0xE02E8 + 32 L` and Piano words. That the audio stays up is inferred from the messages; no DSP audio was rendered.
- **Gate mode does not retrigger.** [arp-gate-flag-trace](arp-gate-flag-trace.md) (2026-11-18) read the pattern records as a retrigger per step. The DSP stream shows one chord ([gate-float-consumer](gate-float-consumer.md), [arp-step-law](arp-step-law.md) section 5, and this run).
- **Scene switching in native** (GUI, plugin, MIDI CC, pedal) only sets `scene_2_active`; it releases nothing.

## Reproduce

```bash
ARGS="target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --eeprom target/oled/eeprom.bin"
ARP="A.run=1 A.mode=0 A.pattern_on=0 A.mst_clk=0 A.rate=100"
BC="B.run=1 B.mode=0 B.pattern_on=0 B.mst_clk=0 B.rate=100"
uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SmoothLead.ns4p --hold 1 --set $ARP \
    --script +60,+64,+67,w300,-60,-64,-67,w300,scene,w500,+72,w500,scene,w500
uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SmoothLead.ns4p --hold 1 --set $ARP \
    --script +60,+64,+67,w300,-60,w300,hold,w400,hold,w300,-64,-67,w400
uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SmoothLead.ns4p --hold 0 --set $ARP \
    --script +60,+64,+67,w300,scene,w400,-60,-64,-67,w500,scene,w400
uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SmoothLead.ns4p --hold 1 \
    --set A.run=1 A.mode=2 A.pattern_on=0 A.mst_clk=0 A.rate=100 \
    --script +60,+64,+67,w300,-60,-64,-67,w500,scene,w500,+72,w500,-72,scene,w500
uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SidechainWhlII.ns4p --hold 1 --set $ARP $BC \
    --script +60,+64,+67,w300,-60,-64,-67,w300,scene,w600,+72,w500,-72,w300,scene,w500
```

The KB Sync, replace, latch and partial-release rows, and the message comparison of the switched-off layer:

```bash
RUN="uv run --with unicorn python tools/arm_arp_hold_scene.py $ARGS --program SmoothLead.ns4p"
$RUN --hold 1 --set $ARP A.kb_sync=1 --script +60,+64,+67,w350,-60,-64,-67,w350,+72,w350
$RUN --hold 0 --set $ARP --script +60,+64,+67,w200,hold,w100,-60,-64,-67,w400
$RUN --hold 1 --set $ARP --script +60,+64,w300,-60,w200,+67,w400
$RUN --hold 0 --set $ARP --script +60,+64,+67,w200,scene,w200 --messages target/scene.txt
$RUN --hold 0 --set $ARP --script +60,+64,+67,w200,w360 --messages target/none.txt
diff <(cut -d' ' -f2- target/scene.txt | sort) <(cut -d' ' -f2- target/none.txt | sort)
```

The panel positions were found by pressing every matrix key with the polarity of [firmware-gesture-timings](firmware-gesture-timings.md) section 4: `(0x02, 0, 6)` moves the section views to scene II, `(0x20, 1, 2)` toggles edit `0x100`.

## Implications

- No switch, no default change: 0 of the 384 factory programs change. 32 run a Synth arpeggiator or Gate, 2 of them store KB Hold on, 5 use Gate mode. Counted over `ns4 convert` of each program (`synth.layer_*.arp_enabled`, `arp.mode` 2) and `tools/arm_program_perf.py::file_values` (`kb_hold`).
- The firmware part of OQ32 is closed. A recording of an arp note against its step is still open.

## Follow-ups

1. A hardware recording: gate length, and whether a switched-off layer is heard to keep playing.
2. Not run: the Triple Pedal Layer Scene functions, MIDI CC scene changes, Master Clock layers. (The per-layer Hold switch was run later, [program-performance](program-performance.md) section 4.)
