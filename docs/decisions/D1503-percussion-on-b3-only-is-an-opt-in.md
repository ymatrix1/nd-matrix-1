### D1503. Percussion on B3 only is an opt-in

- **Status:** accepted (default superseded by [D1898](D1898-percussion-on-b3-only-by-default.md))
- **Decided by:** the organ session, under the standing rule that no default changes there (the flips session flips).
- **Context:** one factory program has percussion on a Farfisa layer and the engine plays it. On the booted ARM harness the percussion edit changes the key writes of the B3 model only, and the LLE renders that program the same with the percussion off ([organ-percussion-path](../research/organ-percussion-path.md) section 3).
- **Decision:** `--percussion-b3-only on` adds the percussion partial on a B3 layer only, B3 Bass excluded. The default keeps playing it on every model that sums drawbars.
- **Why:** it is the measured firmware behaviour and it agrees with the manual, but it changes the default render of a factory program.
- **Alternatives:** gate it by default (a default change); record the gap without a switch (leaves nothing to flip).
- **Impact:** `OrganLayer`, `FirmwareOptions`, [organ-engine](../specs/organ-engine.md) section 3.3.1. The default render is unchanged.
