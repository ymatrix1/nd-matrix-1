# The Pipe key click against the firmware

- **Checked:** 2026-12-29
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / `bank0_SRAM` in the unicorn harness with the factory program `Cathedral Pipes`; factory bank v1.66 rendered with `ns4 render-patch`.
- **Question:** the engine adds a synthetic noise burst at every Pipe key-down and key-up ([manual-audit](manual-audit-2026-12-27.md), p.21). Does the firmware have one?

## 1. Firmware

| Item | Result | Tag |
|---|---|---|
| ARM writes for a Pipe key-down | weight words and coefficient pairs `a`, `1 - a` to PNO; 19 to 22 words a key, no other setup seen | EMPIRICAL (one capture, the words were not traced to their readers) |
| Noise source | none found for the B3 ([organ-bleed-click](organ-bleed-click.md) s4); the Pipe bank matches the native bank line by line with no burst ([pipe-video-gap](pipe-video-gap.md) s4, held notes only) | EMPIRICAL for the Pipe |

## 2. Effect of the burst

`--pipe-key-click off`, note 60, velocity 100, peak 5 ms band level in dB against the held RMS, key-down / key-up.

| Program | Burst | 1.5 to 3 kHz | 3 to 6 kHz | 6 to 12 kHz | Largest sample step |
|---|---|---|---|---|---:|
| Cathedral Pipes | on | -1.4 / -12.6 | -5.6 / -20.0 | -12.2 / -26.1 | 0.066 |
| Cathedral Pipes | off | -23.0 / -13.6 | -32.4 / -25.6 | -44.7 / -28.1 | 0.010 |
| Space Drama II | on | -1.0 / -11.1 | -5.8 / -19.8 | -12.5 / -28.0 | 0.031 |
| Space Drama II | off | -18.1 / -12.1 | -25.9 / -21.3 | -36.4 / -37.4 | 0.008 |

No comparison with the LLE or with a Pipe recording was made. CPU: the burst's filter still runs; no cost change was measured.

## Implications

- The switch is opt-in. A default flip needs the D22 guard and a listening check.

## Follow-ups

1. Compare the Pipe onset against the LLE.
