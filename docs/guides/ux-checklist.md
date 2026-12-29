# Manual UX checklist (PC, DAW and standalone app)

Only what could not be automated. Mark OK or note what you saw (with a screenshot). Time to decode a large piano: a few seconds.

## Preparation

- [ ] Install the version under test (app, VST3 and CLAP). Ableton Live uses VST3; Reaper and Bitwig accept VST3 and CLAP.
- [ ] Have the official OS file and a `.ns4b` backup. Optional: `ns4 library set "<backup>.ns4b"` for the plugin.

## Standalone app

- [ ] On first start, "Select File..." and "Select Sounds..." open the Windows file picker and the app does not freeze while it is open.
- [ ] Drag the OS `.exe`, a `.ns4b` and a `.ns4p` onto the window: an indication appears while the file is over it and loading gives feedback.
- [ ] Sound: play organ, piano and synth; no clicks when turning knobs or changing programs.
- [ ] Change the audio output and the buffer size in Settings > Audio; close and reopen: the choice was kept.
- [ ] Disconnect the audio interface with the app open: does a warning appear? Reconnect, and "Rescan" brings the sound back.
- [ ] MIDI keyboard: notes, velocity, sustain pedal, pitch stick, mod wheel, aftertouch. Does the screen follow?
- [ ] Connect the MIDI keyboard after the app is open: "Rescan" finds it.
- [ ] Panic (`!`) releases all stuck notes.
- [ ] Computer keyboard: `A S D F...` plays, `Z`/`X` octave, `Space` sustain; Ctrl+K, Ctrl+S, Ctrl + / - / 0.
- [ ] Piano off in a program: turn the layer on and check that the sound is the program's (finding 1 of the report).
- [ ] Windows at 125 %, 150 % and 200 % scale: sharp text, nothing cut off, clicks in the right place. Move between two monitors.

## Plugin (repeat in each available DAW: Ableton Live, Reaper, Bitwig)

- [ ] Insert on a MIDI track: the window opens whole, sharp, at the right size; close and reopen several times.
- [ ] Resize the window and use the editor's text size.
- [ ] Play through the track's MIDI and by clicking the on-screen keyboard.
- [ ] Move 10 assorted knobs and buttons (organ, piano, synth, effects): does the sound change for all of them? Note the ones that do nothing.
- [ ] Record automation of a knob and play it back: the knob on screen follows.
- [ ] `Program` parameter: changing it from the DAW changes the name, controls and sound.
- [ ] Save the project, close the DAW and reopen: sound and screen match what was saved.
- [ ] Two instances at the same time: one does not change the other.
- [ ] Space bar with the editor focused: does the DAW transport respond? Ctrl+S saves the project (and does not open the plugin's Save).
- [ ] Change the DAW's buffer and sample rate; do an offline bounce and listen.
- [ ] Machine with no sound library configured: does the editor explain how to load sounds?
