#!/usr/bin/env python3
"""How many factory programs have a delay on, per unit kind, mode and time morph.

Reads the programs of a `.ns4b` archive through `ns4 inspect --json`, and the section and layer
enables of Scene I from the file (`arm_program_routing.scene_views`; `ns4 inspect` has no section
enable). An FX block counts when its layer sounds in Scene I and it has the delay on. Analog is
bit 1 of `delay_mode`; a "morph" is a non zero `delay_rate_morph` on a Digital delay.

    cargo build --release -p nord-core --bin ns4
    python tools/fx_delay_census.py "<backup>.ns4b" --ns4 target/release/ns4

Only counts are printed (D20). Used by `docs/research/fx-delay-fade.md` and `fx-delay-pru.md`.
"""

from __future__ import annotations

import argparse
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arm_program_routing as apr  # noqa: E402
from arm_program_amp_mid import decode  # noqa: E402
from arm_program_load import view_mask  # noqa: E402

GROUPS = {"organ": ("organ",), "piano or synth": ("piano", "synth")}


def layers_on(view: tuple[int, int]) -> list[str]:
    """Letters of the layers of a section that sound, from its Scene I `(section enable, layer
    mask)`: none with the section off; layer A for an enabled section with an empty mask (the
    firmware's view refresh, `arm_program_load.view_mask`)."""
    enable, mask = view
    return [x for i, x in enumerate("abc") if enable and view_mask(mask) >> i & 1]


def fx_blocks(section: dict, letters: list[str]) -> list[dict]:
    """The FX blocks of the layers that sound: `fx_a`/`fx_b`/`fx_c` follow their layer, the
    organ's shared `fx` any of its layers."""
    out = [section[f"fx_{x}"] for x in letters if f"fx_{x}" in section]
    if "fx" in section and letters:
        out.append(section["fx"])
    return out


def delays(program: dict, views: dict, sections: tuple[str, ...]) -> list[dict]:
    """The FX blocks with the delay on, in layers that sound."""
    return [
        block
        for name in sections
        for block in fx_blocks(program.get(name, {}), layers_on(views[name]))
        if block.get("delay_enabled")
    ]


def is_analog(block: dict) -> bool:
    return bool(block["delay_mode"] >> 1 & 1)


def census(programs: list[tuple[dict, dict]], sections: tuple[str, ...]) -> dict[str, int]:
    """Programs with a delay on, with an Analog one, with a Digital one, with a Digital morph."""
    out = {"on": 0, "analog": 0, "digital": 0, "digital_time_morph": 0}
    for program, views in programs:
        blocks = delays(program, views, sections)
        if not blocks:
            continue
        digital = [b for b in blocks if not is_analog(b)]
        out["on"] += 1
        out["analog"] += len(digital) < len(blocks)
        out["digital"] += bool(digital)
        out["digital_time_morph"] += any(any(b["delay_rate_morph"].values()) for b in digital)
    return out


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs the local backup
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("ns4b", type=Path)
    ap.add_argument("--ns4", type=Path, default=Path("target/release/ns4"))
    args = ap.parse_args(argv)
    with zipfile.ZipFile(args.ns4b) as archive:
        blobs = [archive.read(n) for n in archive.namelist() if n.endswith(".ns4p")]
    with ThreadPoolExecutor(4) as pool:
        decoded = list(pool.map(lambda b: decode(args.ns4, b), blobs))
    views = [apr.scene_views(b[apr.HEADER : apr.HEADER + 820])[0] for b in blobs]
    programs = list(zip(decoded, views, strict=True))
    print(f"{len(programs)} programs")
    for name, sections in GROUPS.items():
        print(f"{name}: {census(programs, sections)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
