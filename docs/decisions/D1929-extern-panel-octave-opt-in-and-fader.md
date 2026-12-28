### D1929. An Extern layer's panel octave shift is opt-in, its fader is sent from every render path

- **Status:** accepted
- **Decided by:** research task (bean ns4-xtrn).
- **Context:** The manual (p.46-47) lets OCTAVE SHIFT and the layer fader act on an Extern layer. Notes follow `ExternLayer::octave_shift`, which no control, host parameter or program writes. The fader's CC7 was polled only by `process_block`, which neither the standalone nor the plugin calls. No firmware or LLE run covers either.
- **Decision:** OCTAVE SHIFT moves Extern notes only with `--extern-octave-shift` (`extern_out.panel_octave`, default off). Every render pass polls the fader, so the app and the plugin send CC7 as the engine's block path already did. A program-like load (program, section preset, Live or program recall, Undo / Redo, any state swap) sends CC7 only for a layer with Send On Load on; with it off the loaded level is recorded as sent, so only a later fader move goes out.
- **Why:** A default change needs firmware or LLE validation, and the octave has only the manual. The fader is not a new default: the engine's block path already sent it.
- **Alternatives:** Octave on by default with a legacy switch (not validated); a Settings checkbox (more plumbing for an unvalidated option).
- **Impact:** Default notes are unchanged. The app and plugin now send CC7 on a fader move of an Extern layer. With Send On Load on, a load that changes the level sends CC7, a section preset load included (it sends no bank / program or CC values).
