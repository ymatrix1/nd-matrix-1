### D1572. BITDEP replaces what is below the bit FIFO write pointer

- **Status:** accepted
- **Decided by:** the porting session
- **Context:** `BFFWRP =` keeps the FIFO contents (also on the ADSP-21571 simulator), and the model's `BITDEP` ORed into them. The SY unpacker sets `BFFWRP = 0` and deposits at every sample loop, so loops decoded to noise from the second block.
- **Decision:** `BITDEP` writes its field below the valid bits and clears the rest.
- **Why:** With it the chip ring equals the loop block after block. Factory loops play on the hardware, so the chip cannot mix the old bits in. EMPIRICAL: no hardware or simulator run of this case.
- **Alternatives:** clear the register on `BFFWRP =` (against the simulator); keep the OR.
- **Impact:** `nord-sharc` `core/bitfifo.rs`. Only the SY image is known to use the FIFO. Manual cases, where the bits below the pointer are zero, are unchanged.
