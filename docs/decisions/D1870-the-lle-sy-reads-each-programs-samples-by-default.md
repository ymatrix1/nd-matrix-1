### D1870. The LLE SY reads each program's samples by default

- **Status:** accepted
- **Decided by:** the orchestrating session, 2026-12-27. The owner did not review this default. It rests on the owner's delegation "decide and continue autonomously" (translated from Portuguese) and on the LLE priority of [D1851](D1851-lle-work-that-serves-the-core-comes-first.md). It changes the LLE only, and `--sy-pcm-feed` undoes it.
- **Context:** the SY ran on a decoded PCM feed with its staging buffers filled with a made-up header word. The chain that reads a real file was opt-in and took one file.
- **Decision:** the external-port chain is the default. The files are the ones named on the command line, else each SAMPLE layer's own from the user's library. `STAGING_FILL` is removed. `--sy-pcm-feed` keeps the old feed. LLE real time is not a goal ([D1851](D1851-lle-work-that-serves-the-core-comes-first.md)).
- **Why:** the LLE is the core's reference, and a reference must play the program's own samples through the firmware's own unpacker. Evidence: [sy-chain-sample-file](../research/sy-chain-sample-file.md).
- **Alternatives:** keeping the PCM feed as the default (no Fast Atk start, no loop); serving the whole library as flash and letting the ARM mount it (only 103 of 195 samples fit, [lle-flash-reads](../research/lle-flash-reads.md)).
- **Impact:** digests of sample programs change; local golden pins need `--write`. A run with no file gives the SY no sample data.
