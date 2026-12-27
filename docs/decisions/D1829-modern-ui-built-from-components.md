### D1829. The Modern UI is built from egui components with typed props and events
- **Status:** proposed
- **Decided by:** the owner asked for components in egui; this shape is proposed by the implementing session.
- **Context:** The widgets were free functions in one 1300-line file that wrote `&mut` state and held literal sizes, so alignment could only be fixed call by call and tested only through whole screens.
- **Decision:** One module per control or container in `modern_ui/components`: a props struct, `show(ui)` and `Shown { response, event }`. Sizes and component colours are tokens in `theme/tokens.rs`. A headless gallery tests every state. `widgets.rs` keeps the old signatures as an adapter.
- **Why:** A component can be tested alone, and one token change moves every instance. egui stays; nothing is redone.
- **Alternatives:** A web or React front end (rejected: a rewrite of the standalone and the plugin editor). Changing every bay call site at once (rejected for now: it collides with the open control PRs).
- **Impact:** `modern_ui/components`, `modern_ui/shell`, `modern_ui/bays/synth`, `theme/tokens.rs`, `docs/specs/visual-style-and-panel.md` section 12. Painted output unchanged.
