### D1851. LLE work that serves the core comes first; real time is left to the core

- **Status:** accepted
- **Decided by:** the repo owner, 2026-12-27, in chat: "From the LLE, anything that helps improve the app and core we can give priority to; I think only running in real time we leave to the core." (translated from Portuguese)
- **Context:** the LLE has open accuracy faults that distort the comparisons the core is ported against, and a real-time effort that is NO-GO today.
- **Decision:** LLE accuracy work that helps the core or the app has priority. The LLE is not required to run in real time; the core is what plays live.
- **Why:** the core ships to users; the LLE is its oracle.
- **Alternatives:** pursuing the real-time LLE backend now; stopping LLE work.
- **Impact:** `ns4-lle3`, `ns4-lle6` and `ns4-lle7` wait. Nothing is removed. The orchestrating session, not the owner, chose the order within that priority: piano post stage, synth tap release and sample feed first.
