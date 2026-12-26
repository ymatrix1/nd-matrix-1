#!/usr/bin/env python3
"""Factory tier of `score.py`: the census note of every program, core against the LLE.

The core side is `lle_census_native` (parallel), the oracle options and the row metrics are those
of `lle_full_census` and `lle_census_metrics`, imported and unchanged, so a row equals the census
CSV row. What differs: oracle renders come from `score_cache`, and the core is rendered again only
when its binary, the backup, the wave tables, the flags or the shard's program list changed.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import signal
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_census_metrics as cm
import lle_full_census as fc
import score_cache


def entries_of(ns4: Path, backup: Path) -> list[str]:
    """`.ns4p` entry names of the backup, in the order `ns4` lists them, then sorted."""
    cmd = [str(ns4), "backup", str(backup), "--list", ".ns4p"]
    out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    return sorted(line.rsplit(" (", 1)[0] for line in out.splitlines() if line.endswith(")"))


def core_stamp(exe: Path, backup: Path, entries: list[str], flags: list[str]) -> str:
    st = backup.stat()
    tables = os.environ.get("NS4_WAVE_TABLES", "")
    parts = [
        score_cache.file_hash(exe),
        f"{st.st_size} {st.st_mtime_ns}",
        score_cache.file_hash(Path(tables)) if os.path.isfile(tables) else tables,
        *flags,
        *entries,
    ]
    return hashlib.sha256("\n".join(parts).encode()).hexdigest()


def render_core(
    exe: Path,
    backup: Path,
    work: Path,
    entries: list[str],
    jobs: int,
    flags: list[str],
    mixed_piano: bool = False,
) -> bool:
    """Renders the core side unless the finished one still matches; True when it rendered. A new
    render starts from an empty directory: `lle_census_native` keeps programs it finds."""
    stamp = core_stamp(exe, backup, entries, flags) + ("\nmixed-piano" if mixed_piano else "")
    mark = work / "core.stamp"
    if mark.exists() and mark.read_text() == stamp and (work / "index.jsonl").exists():
        return False
    work.mkdir(parents=True, exist_ok=True)
    mark.unlink(missing_ok=True)
    for name in ("progs", "sounds", "native", "lle"):
        shutil.rmtree(work / name, ignore_errors=True)
    only = work / "entries.txt"
    only.write_text("".join(f"{e}\n" for e in entries), encoding="utf-8")
    for n in [jobs, 1] if jobs > 1 else [1]:
        cmd = fc.native_command(exe, backup, work, n, only)
        rc = subprocess.run([*cmd, *flags], check=False, stdout=sys.stderr).returncode
        if rc != -signal.SIGKILL:  # killed for memory: once more with one job
            break
        print(f"core render with {n} jobs was killed", file=sys.stderr, flush=True)
    if rc != 0:
        raise subprocess.CalledProcessError(rc, cmd)
    mark.write_text(stamp)
    return True


def variants(row: dict) -> list[str]:
    return ["wet"] if fc.has_no_effects(row) else ["wet", "dry"]


def render_oracle(
    work: Path, lle_dir: Path, exe: Path, rows: list[dict], cache: Path, jobs: int, stamp: str
) -> dict:
    """Fills `work/lle` from the cache, running the oracle for the misses only."""
    wanted = [(r, v) for r in rows if "error" not in r for v in variants(r)]

    def one(job: tuple[dict, str]) -> str:
        row, variant = job
        digest = score_cache.key(row, variant, stamp)
        if score_cache.fetch(cache, digest, work, row["slug"], variant):
            return "cached"
        result = fc.run_oracle(work, lle_dir, exe, row, variant)
        print(f"oracle {row['slug']} {variant} {result}", file=sys.stderr, flush=True)
        if result["rc"] != 0:
            return "failed"
        score_cache.store(cache, digest, work, row["slug"], variant)
        return "rendered"

    with ThreadPoolExecutor(jobs) as pool:
        done = list(pool.map(one, wanted))
    return {k: done.count(k) for k in ("cached", "rendered", "failed")}


def run(
    *,
    bin_dir: Path,
    backup: Path,
    lle_dir: Path,
    work: Path,
    cache: Path,
    shard: tuple[int, int],
    jobs: int,
    core_jobs: int,
    flags: list[str],
    limit: int | None = None,
    mixed_piano: bool = False,
) -> tuple[list[dict], dict]:
    """Unranked census rows of this shard and what was done (counts and seconds)."""
    native = (bin_dir / "lle_census_native").resolve()
    oracle = (bin_dir / "lle_engine_run").resolve()
    entries = entries_of(bin_dir / "ns4", backup)[:limit][shard[0] - 1 :: shard[1]]
    start = time.monotonic()
    rendered = render_core(native, backup, work, entries, core_jobs, flags, mixed_piano)
    core_s = time.monotonic() - start
    if mixed_piano:
        fc.mark_mixed_piano(work)
    index = fc.load_index(work)
    stamp = fc.oracle_stamp(lle_dir, oracle)
    start = time.monotonic()
    counts = render_oracle(work, lle_dir, oracle, index, cache, jobs, stamp)
    oracle_s = time.monotonic() - start
    rows = []
    for row in index:
        if "error" in row:
            out = dict.fromkeys(cm.FIELDS, "")
            out.update(slug=fc_slug(row["entry"]), status="native_failed", config="fw")
        else:
            out = cm.measure_row(work, row)
        rows.append(out)
    info = {
        "programs": len(entries),
        "core_rendered": rendered,
        "core_s": round(core_s, 1),
        "oracle": counts,
        "oracle_s": round(oracle_s, 1),
        "oracle_stamp": hashlib.sha256(stamp.encode()).hexdigest()[:16],
        "core_stamp": json.dumps([score_cache.file_hash(native), *flags]),
    }
    return rows, info


def fc_slug(entry: str) -> str:
    """Readable key of an entry whose core render failed (it has no index slug)."""
    return Path(entry).stem
