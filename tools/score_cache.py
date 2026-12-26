#!/usr/bin/env python3
"""Content-keyed cache of the LLE renders of `score.py`.

The key covers what the oracle run reads: the harness binary, the chip images, the `NS4_LLE_*`
switches and SHARC tier, the run options with every file replaced by the hash of its content, the
program bytes and its slug (its name in the EEPROM). Paths, work directories and shard numbers do
not enter it, so a render is made once per machine. The cache holds vendor-derived audio: it lives
outside the repository (D20, D128).
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import threading
from pathlib import Path

import lle_full_census as fc

DEFAULT = Path.home() / ".cache" / "nd-matrix-score" / "lle"

_hashes: dict[tuple[str, int, int], str] = {}
_lock = threading.Lock()


def file_hash(path: Path) -> str:
    """SHA-256 of a file, remembered while its size and modification time stay."""
    st = os.stat(path)
    memo = (str(path), st.st_size, st.st_mtime_ns)
    with _lock:
        if memo in _hashes:
            return _hashes[memo]
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while block := f.read(1 << 20):
            h.update(block)
    with _lock:
        _hashes[memo] = h.hexdigest()
    return h.hexdigest()


def by_content(arg: str) -> str:
    """An option value with a file (also as `LAYER=FILE`) replaced by its content hash."""
    head, sep, tail = arg.partition("=")
    if sep and os.path.isfile(tail):
        return f"{head}={file_hash(Path(tail))}"
    return file_hash(Path(arg)) if os.path.isfile(arg) else arg


def key(row: dict, variant: str, stamp: str, env: dict[str, str] | None = None) -> str:
    """Cache key of one oracle run; `stamp` is `lle_full_census.oracle_stamp`."""
    env = dict(os.environ) if env is None else env
    env = fc.oracle_env(row, env)
    program = row["dry_program" if variant == "dry" else "program"]
    parts = {
        "oracle": stamp,
        "env": sorted((k, v) for k, v in env.items() if k.startswith("NS4_LLE_")),
        "chips": sorted(fc.oracle_chips(row).items()),
        "args": [by_content(a) for a in fc.oracle_config(row, variant)],
        "program": file_hash(Path(program)),
        "slug": row["slug"],
    }
    return hashlib.sha256(json.dumps(parts, sort_keys=True).encode()).hexdigest()


def _copy(src: Path, dst: Path) -> None:
    """Atomic copy: a reader never sees half a file."""
    dst.parent.mkdir(parents=True, exist_ok=True)
    tmp = dst.with_name(f"{dst.name}.{os.getpid()}.{threading.get_ident()}.tmp")
    shutil.copyfile(src, tmp)
    os.replace(tmp, dst)


def entry(cache: Path, digest: str) -> tuple[Path, Path]:
    base = cache / digest[:2] / digest
    return base.with_suffix(".wav"), base.with_suffix(".json")


def fetch(cache: Path, digest: str, work: Path, slug: str, variant: str) -> bool:
    """Puts a cached render where `lle_census_metrics` reads it. On a miss any older render of
    this program and variant is removed, so a stale one is never measured."""
    wav, status = fc.paths(work, slug, variant)
    cached_wav, cached_status = entry(cache, digest)
    if cached_wav.exists() and cached_status.exists():
        _copy(cached_wav, wav)
        _copy(cached_status, status)
        return True
    wav.unlink(missing_ok=True)
    status.unlink(missing_ok=True)
    return False


def store(cache: Path, digest: str, work: Path, slug: str, variant: str) -> None:
    """Saves a finished render; the status goes last, so `fetch` sees a whole entry or none."""
    wav, status = fc.paths(work, slug, variant)
    cached_wav, cached_status = entry(cache, digest)
    _copy(wav, cached_wav)
    _copy(status, cached_status)
