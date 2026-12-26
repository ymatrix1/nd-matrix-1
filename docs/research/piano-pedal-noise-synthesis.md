# Modelled piano pedal noise: published methods and open source

- **Checked:** 2026-12-23
- **Sources:** web search and shallow clones of public repositories (read only, nothing run). Levels below come from `ns4 render-patch` on the factory White Grand (bank kept in `.reference/`).
- **Question:** which published method or open-source code can make a better mechanical pedal noise than the filtered-noise thump in `piano.rs`?

The hardware plays a recording we do not have ([piano-pedal-noise-resonance](piano-pedal-noise-resonance.md)). Anything here is our own sound, chosen by ear.

## 1. Open source

| Project | Licence | What it does for pedal and damper noise | Use here |
|---|---|---|---|
| [kasper0406/piano-emulator](https://github.com/kasper0406/piano-emulator) `b7e6caf` | MIT | `engine/src/noise.rs`: white noise, band-pass pair, exponential envelope; one burst for pedal down, one for up, scaled by the dampers that move; rumble stops when the dampers return. `engine/src/preset.rs` quotes values measured on the Salamander library: down 77 Hz centroid, 5.76 s to -40 dB, -35.8 dB; up 187 Hz, 0.32 s, -42.4 dB | Ideas and the measured values. No code copied |
| [jeffbaumes/pianny](https://github.com/jeffbaumes/pianny) `c8fb02f` | MIT | `src/piano.c`: a "low thud + faint rustle" noise burst per direction. `src/piano.h` values fitted to the Maestro Concert Grand: rise 6 ms, decay 30 / 25 ms, band 90..300 Hz down and 50..115 Hz up, down 2.4 dB above up | Ideas and values. No code copied |
| [albos-inc/mathsound](https://github.com/albos-inc/mathsound) `98a9150` | MIT or Apache-2.0 | Dampers and pedal resonance; its release noise is a recording | Not used |
| [xiaofei1412/My-Neuro-Physical-Piano](https://github.com/xiaofei1412/My-Neuro-Physical-Piano) `9af4ee7` | MIT | Neural pedal estimation and damper inertia (PyTorch) | Not used |
| [VladPetk/nn_physical_model_piano](https://github.com/VladPetk/nn_physical_model_piano) `53fb6d2` | No licence file | Learned noise bank | Not used: unclear licence |
| Phyano (`arrow-program/phyano`) | GPL-3.0 (per search result) | Colliding pedal levers and dampers | Not opened: copyleft |

## 2. Published methods

| Method or fact | Source | Read |
|---|---|---|
| Modal synthesis of impacts: damped resonators excited by a contact-force pulse; a shorter contact excites higher modes | K. van den Doel, D. K. Pai, "The sounds of physical shapes", Presence 7(4), 1998 | Standard method, not re-read today |
| Action noise ends near 2 kHz; structure modes at about 38 (body), 95 and 330 (keybed), 100 (soundboard), 250 Hz (rim) | A. Askenfelt, STL-QPSR 34(4), 1993 | Only the summary in piano-emulator `PHYSICS.md` s5 |
| Upright soundboard: lowest modes spaced about 22 Hz, loss factor about 2% | K. Ege et al., [arXiv 1212.3068](https://arxiv.org/pdf/1212.3068) | Search summary only |
| Sustain pedal lengthens decays and couples strings | Lehtonen et al., [JASA 122(3), 2007](https://aaltodoc.aalto.fi/server/api/core/bitstreams/45796fb4-439f-4994-9353-c554f63d304c/content) | Search summary only |
| Sustain-pedal resonance by parallel second-order filters; names the mechanism noise as open work | B. Bank et al., [DAFx-08](https://home.mit.bme.hu/~bank/publist/dafx08ped.pdf) | Search summary only |

No paper with a synthesis model of the pedal mechanism noise itself was found.

## 3. What was built (`crates/nord-core/src/piano/pedal_noise/`)

Everything is ASSUMED. It is the default since D1424 (owner, by ear) and replaced the filtered-noise thump; `Pedal Noise` still turns it off.

| Layer | Method |
|---|---|
| Knock | Raised-cosine contact pulse into 12 body modes, 38..1490 Hz, each with a pan position |
| Felt rustle | 350..1800 Hz noise, partly independent left and right |
| Stop click | 0.9..2.4 kHz noise, about 1 ms, louder for a fast foot |
| Rumble (down only) | 45..95 Hz noise, 3 s to -60 dB, ended when the dampers return |
| Strings (down only) | Noise send into the existing 12 resonators (damper lift) |
| Down / up | Separate mode gains, timing and envelopes: down is rustle then knock, up is knock then a short brush |
| Soft, sostenuto | Lighter events of their own |
| Speed | From the CC64 travel time between a stop and the switching point, read from every value (also those the default CC64 law ignores); a switch pedal reads as fast. A pause of 0.25 s or a turn starts a new movement. Only a pedal that reaches the layer counts. Slower: later, longer, softer |
| Variation | Contact time, delay, mode gains, levels and click position drawn from a seeded generator at each press |

## 4. Measured on the White Grand (EMPIRICAL)

Pedal only, first 300 ms after a full press and release, `--cc 64:127@24000 --cc 64:0@96000`:

| | Old down | New down | Old up | New up |
|---|---|---|---|---|
| RMS, dBFS | -43.8 | -43.9 | -55.8 | -51.2 |
| Peak, dBFS | -32.7 | -27.8 | -43.7 | -32.8 |
| Energy below 40 Hz, dB of total | -1 | -8 | -1 | -8 |
| Energy 40..150 Hz, dB of total | -17 | -1 | -17 | -2 |

These numbers compare the thump that was replaced ("old") with the model. Most of the old thump was below 40 Hz, which small speakers do not reproduce. At equal RMS the new one is therefore heard as louder. `Piano Pedal Noise Level` still scales both.

Licences of the recordings those two projects measured (we read their numbers and use no audio): Salamander Grand Piano V3 is CC BY 3.0 (Alexander Holm). Maestro Concert Grand is all rights reserved (Mats Helgesson, `mcgreadme.txt` in its [repository](https://github.com/sfzinstruments/MatsHelgesson.MaestroConcertGrandPiano)): free to pass on unmodified, not to sell. Do not add it, or anything cut from it, to this repository.

## Implications

- The model is a stand-in. A `.npdl` recording would replace it.
- Nobody has compared it with an instrument. The owner judged it by ear.

## Follow-ups

1. Tune levels and layer balance if the owner asks.
2. Compared against the Salamander `pedalD` / `pedalU` files on 2026-12-24: [piano-pedal-noise-compare](piano-pedal-noise-compare.md).
