### D0000. The sample zone follows the layer octave by default

- **Status:** accepted
- **Decided by:** owner (standing approval of validated defaults: "pode ligar tudo q estiver validado"), applied by an agent
- **Context:** the default picked a sample zone by the struck key and then transposed it by the layer octave, so an octave-shifted layer played the wrong recording (26 % of the plain sample voices of the census had another zone, octave and the other causes together). On the forum program "Hey Brother" the trombone lost 10 to 35 dB at harmonics 7 to 12 ([forum-resonance-hey-brother-hardware](../research/forum-resonance-hey-brother-hardware.md) finding 1).
- **Decision:** the zone is picked by the key plus the layer Octave Shift. Only the zone choice moves: the default pitch law stays equal tempered, and `--sample-pitch fw` stays opt-in. `--legacy-synth-sample-zone-octave` and `--legacy-all` restore the struck key.
- **Why:** firmware. The ARM picks the zone by that key ([sample-pitch-census](../research/sample-pitch-census.md) s4; 921 of 922 plain voices on the same zone under the firmware law, s12).
- **Alternatives:** flip all of `--sample-pitch fw` (rejected here: its s11 still lists ASSUMED parts in Unison and zone crossfade).
- **Impact:** only `SAMPLES` layers with an octave shift whose sample has another zone there. The sounding pitch does not move.
