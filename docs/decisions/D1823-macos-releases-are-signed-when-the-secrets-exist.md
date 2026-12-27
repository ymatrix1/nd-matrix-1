### D1823. macOS releases are signed and notarized when the Apple secrets exist

- **Status:** accepted 2026-12-27
- **Decided by:** the repo owner (approved the orchestrator's recommendation: "I approve everything you recommend" (translated from Portuguese))
- **Context:** macOS builds are unsigned, so Gatekeeper blocks them until the user clears the quarantine flag.
- **Decision:** `release.yml` signs with Developer ID and notarizes through `tools/macos_sign.py` when all seven repository secrets exist ([RELEASING](../RELEASING.md#macos-signing-and-notarization)). With none the release is built as before; with some the macOS job fails. No entitlements.
- **Why:** The change can merge before the Apple account exists, and a half configured account cannot ship unsigned files by accident.
- **Alternatives:** A repository variable as an extra switch (one more thing to set); Apple ID with an app password instead of a team API key (tied to a person); ad hoc signing (does not pass Gatekeeper).
- **Impact:** `.github/workflows/release.yml`, `tools/macos_sign.py`, `tools/release_installers.py`, `docs/RELEASING.md`, bean `ns4-m5gn`. Updater signature checks stay open (TD-36).
