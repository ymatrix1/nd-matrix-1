### D1948. Firmware Unison voices are panned by tan(pi/8)

- **Status:** proposed (accepted on merge)
- **Decided by:** pending owner review. The owner's standing rule (translated from Portuguese): "go on flipping what is validated against firmware".
- **Context:** the engine panned a Unison voice with 0.43 in its weaker channel, fitted from a hardware video. The ARM writes the lane weights 0.92388 / 0.38268, and the stereo output of a full-machine run reads 0.414 ([synth-unison-pan-lle](../research/synth-unison-pan-lle.md)).
- **Decision:** the Analog (except SUPER and MULTI) and Wavetable unison with the firmware weights use `tan(pi/8)`. `--legacy-synth-unison-weights` restores 0.43 together with the older loudness.
- **Why:** the value is read from the firmware and from the machine's output; the video reading of 0.43 to 0.45 is a compressed recording of the same quantity.
- **Alternatives:** keep 0.43 (rejected: it differs from the machine); a separate switch for the pan (rejected: one more option for a change under 0.2 dB); apply it to SUPER and MULTI as well (rejected: the machine has no partner voices there, its wave stage mixes the lanes, [synth-stage-unison](../research/synth-stage-unison.md)).
- **Impact:** default renders change for 31 of 384 factory programs, largest +0.12 dB. No clamped frame, NaN or silence changes. The 17-clip D22 guard was not run: the clips are not in the repository.
