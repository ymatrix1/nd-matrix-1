#!/usr/bin/env python3
"""One scoring tool: hardware pairs, factory census (core against LLE), program sweep, clip alarm.

    cargo build --release -p nord-core --bin ns4 -p nord-tools \
        --bin lle_census_native --bin lle_engine_run --bin program_sweep
    uv run python tools/score.py run --out OUT --backup BK.ns4b \
        [--pairs DIR] [--lle-dir DIR] [--sweep] [--sweep-baseline merged.json] \
        [--clips result.json] [--shard K/N] [--jobs J]
    uv run python tools/score.py merge OUT/shard-*.json --out OUT

A tier runs when its input is given: `--pairs` (hardware), `--lle-dir` (factory), `--sweep`,
`--clips`. Method: `docs/research/score-tool.md`. `OUT` and the cache hold vendor-derived and
third party audio: keep them out of the repository (D20, D128).
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time
from pathlib import Path

import score_cache
import score_factory
import score_health
import score_mem
import score_pairs
import score_report

ROOT = Path(__file__).resolve().parents[1]
STATES = ROOT / "docs" / "research" / "data" / "guard_17_states.json"


def parse_shard(text: str) -> tuple[int, int]:
    """`K/N` with `1 <= K <= N`."""
    k, sep, n = text.partition("/")
    if not (sep and k.isdigit() and n.isdigit() and 1 <= int(k) <= int(n)):
        raise argparse.ArgumentTypeError(f"--shard needs K/N with 1 <= K <= N, got {text!r}")
    return int(k), int(n)


def run_tiers(ns: argparse.Namespace) -> dict:
    """The result file of this shard."""
    k, n = ns.shard
    result: dict = {"schema": score_report.SCHEMA, "shard": [k, n], "info": {}}
    out = ns.out.resolve()
    free = score_mem.available_gb()
    core_jobs = score_mem.fit(ns.jobs, score_mem.NATIVE_GB, free)
    if ns.pairs:
        start = time.monotonic()
        pairs = score_pairs.discover(ns.pairs.resolve())[k - 1 :: n]
        ns4 = (ns.bin / "ns4").resolve()
        result["hw"] = score_pairs.run(pairs, ns4, ns.backup, out / "work", core_jobs)
        result["info"]["hw"] = {
            "seconds": round(time.monotonic() - start, 1),
            "core_stamp": score_cache.file_hash(ns4),
        }
        names = {p["id"]: p["name"] for p in pairs}
        (out / f"pair-names-{k}-of-{n}.json").write_text(json.dumps(names, indent=1))
    if ns.lle_dir:
        result["factory"], result["info"]["factory"] = score_factory.run(
            bin_dir=ns.bin,
            backup=ns.backup,
            lle_dir=ns.lle_dir,
            work=out / "work" / f"factory-{k}-of-{n}",
            cache=ns.cache,
            shard=ns.shard,
            jobs=ns.jobs,
            core_jobs=core_jobs,
            flags=ns.core_flag,
            limit=ns.limit,
            mixed_piano=ns.mixed_piano,
        )
    if ns.sweep:
        start = time.monotonic()
        exe = (ns.bin / "program_sweep").resolve()
        total = len(score_factory.entries_of(ns.bin / "ns4", ns.backup)[: ns.limit])
        jobs = score_mem.fit(ns.jobs, score_mem.SWEEP_GB, free)
        result["sweep"] = score_health.run_sweep(exe, ns.backup, ns.shard, jobs, ns.frames, total)
        result["info"]["sweep"] = {
            "seconds": round(time.monotonic() - start, 1),
            "core_stamp": score_cache.file_hash(exe),
        }
        if ns.sweep_baseline:
            base = json.loads(ns.sweep_baseline.read_text(encoding="utf-8"))
            result["sweep_baseline"] = base["sweep"]
    if ns.clips and k == 1:
        result["clips"] = {
            "now": score_health.clip_scores(ns.clips, ns.clip_variant, "b"),
            "before": score_health.clip_scores(ns.clips_baseline, ns.clip_variant, "b"),
        }
    return result


def write_report(result: dict, out: Path, name: str, top: int) -> dict:
    report = score_report.scored(result)
    text = score_report.markdown(result, report, top)
    (out / f"{name}.md").write_text(text, encoding="utf-8")
    (out / f"{name}-scored.json").write_text(json.dumps(report, indent=1), encoding="utf-8")
    print(text)
    return report


def cmd_run(ns: argparse.Namespace) -> int:
    if not (ns.pairs or ns.lle_dir or ns.sweep or ns.clips):
        raise SystemExit("nothing to do: give --pairs, --lle-dir, --sweep or --clips")
    if (ns.lle_dir or ns.sweep) and not ns.backup:
        raise SystemExit("--lle-dir and --sweep need --backup")
    ns.out.mkdir(parents=True, exist_ok=True)
    result = run_tiers(ns)
    k, n = ns.shard
    name = f"shard-{k}-of-{n}"
    (ns.out / f"{name}.json").write_text(json.dumps(result), encoding="utf-8")
    report = write_report(result, ns.out, f"report-{k}-of-{n}", ns.top)
    broken = report.get("sweep", {}).get("failing")
    broken = broken or any(r["status"] == "failed" for r in result.get("hw", []))
    broken = broken or result["info"].get("factory", {}).get("oracle", {}).get("failed")
    return 1 if broken else 0


def cmd_merge(ns: argparse.Namespace) -> int:
    shards = [json.loads(p.read_text(encoding="utf-8")) for p in ns.shards]
    try:
        result = score_report.merge(shards, ns.partial)
    except ValueError as e:
        raise SystemExit(str(e)) from e
    ns.out.mkdir(parents=True, exist_ok=True)
    (ns.out / "merged.json").write_text(json.dumps(result), encoding="utf-8")
    write_report(result, ns.out, "report", ns.top)
    return 0


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    run = sub.add_parser("run", help="render and score one shard")
    run.add_argument("--out", type=Path, required=True)
    run.add_argument("--backup", type=Path, help="factory .ns4b")
    run.add_argument("--pairs", type=Path, help="directory of *.pair.json (hardware tier)")
    run.add_argument("--lle-dir", type=Path, help="chip images (factory tier)")
    run.add_argument("--cache", type=Path, default=score_cache.DEFAULT, help="LLE render cache")
    run.add_argument("--sweep", action="store_true", help="run the program sweep")
    run.add_argument("--sweep-baseline", type=Path, help="a merged.json or shard of an older sweep")
    run.add_argument("--frames", type=int, default=96000, help="frames per sweep render")
    run.add_argument("--clips", type=Path, help="synth_validate.py result (alarm tier)")
    run.add_argument("--clips-baseline", type=Path, default=STATES)
    run.add_argument("--clip-variant", default="strip+st+tbl")
    run.add_argument("--bin", type=Path, default=ROOT / "target" / "release")
    run.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    run.add_argument("--shard", type=parse_shard, default=(1, 1), help="K/N")
    run.add_argument("--limit", type=int, help="first N programs only (factory and sweep)")
    run.add_argument("--mixed-piano", action="store_true", help="as lle_full_census.py")
    run.add_argument(
        "--core-flag",
        action="append",
        default=[],
        help="engine flag of the factory core, as --core-flag=--x",
    )
    run.add_argument("--top", type=int, default=10)
    run.set_defaults(func=cmd_run)
    m = sub.add_parser("merge", help="join shard files and recompute the scores")
    m.add_argument("shards", type=Path, nargs="+")
    m.add_argument("--out", type=Path, required=True)
    m.add_argument("--partial", action="store_true", help="allow missing shards")
    m.add_argument("--top", type=int, default=10)
    m.set_defaults(func=cmd_merge)
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    return ns.func(ns)


if __name__ == "__main__":
    sys.exit(main())
