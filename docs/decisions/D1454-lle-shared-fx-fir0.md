### D1454. The LLE engine shares one FIR0 between the two FX chips, opt-in

- **Status:** superseded by [D1744](D1744-lle-fx-fir-default.md)
- **Decided by:** agent (LLE FX completeness task, set by the orchestrator session)
- **Context:** The FX chip has one FIR0; core 2's kick runs both cores' TCB chains, and core 2 first waits for core 1's pass counter through the core window. The engine's chips are private, and the stand-in counter never reaches the kick value ([fx-synth-cabinet](../research/fx-synth-cabinet.md) s7).
- **Decision:** `NS4_LLE_FX_FIR=1` records core 2's kick and runs the chain over both memories after its pass, and replaces the stand-in with core 1's counter. A device hook slot on the sequential bus carries it. Default off.
- **Why:** The chain then runs on the same passes as on the hardware, without changing any default render.
- **Alternatives:** One SHARC address space for both chips: a much larger change to the bus and the cores. Feeding the counter through the core aliases: they need the window log and do not run the accelerator.
- **Impact:** Only runs with the variable differ. Threaded and tiered buses do not run it. The chain's audio is not yet compared with the hardware.
