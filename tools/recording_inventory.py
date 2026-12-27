#!/usr/bin/env python3
"""Builds the tables of ``docs/research/recording-inventory.md``.

``links NOTES``: every video, forum and SoundCloud link cited by the research notes, with the
notes that cite it. ``files LIST``: size and SHA-256 of downloaded files; ``LIST`` is a TSV of
``set, page URL, file URL, local path``. ``verify CSV DIR``: check files of ``DIR`` against a
``files`` CSV. Links lose ``sid=`` (a login session). Nothing is downloaded here.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import re
import sys
from pathlib import Path
from typing import Iterable, Sequence
from urllib.parse import parse_qsl, unquote, urlencode, urlsplit, urlunsplit

URL = re.compile(r"https?://[^\s<>()\[\]\"'`|]+")
#: A YouTube id: from a URL, or as yt-dlp writes it in a file name (``... [id].webm``).
YOUTUBE = re.compile(
    r"(?:youtube\.com/watch\?v=|youtube\.com/shorts/|youtu\.be/|youtube\.com/embed/)"
    r"([A-Za-z0-9_-]{11})|\[([A-Za-z0-9_-]{11})\]\.(?:webm|mp4|mkv)"
)
#: VERIFIED by reading the notes: videos they name by id alone, without a URL.
BARE_IDS = (
    "-olO1CEEjtY",
    "0-upeS5SzbE",
    "9OQdETpuIE8",
    "DaMGni-pgPb",
    "DcmqHBcJCs1",
    "NVMtX0epXog",
    "OWQHkuJNDQ4",
    "SuilmCpKeps",
    "_zksT69H30c",
    "hR31DQrxfT4",
    "ojUiNlWII-M",
    "ox_S2vsMY3c",
    "qde8OVkL6RI",
    "z0UQuhlwkWI",
    "zhdWGoWux1w",
)
LINK_HOSTS = ("norduserforum.com", "soundcloud.com")


def clean(url: str) -> str:
    """``url`` without ``sid=``, trailing punctuation or ``&amp;``."""
    parts = urlsplit(url.rstrip(".,;:*").replace("&amp;", "&"))
    query = [(k, v) for k, v in parse_qsl(parts.query, keep_blank_values=True) if k != "sid"]
    return urlunsplit(parts._replace(query=urlencode(query)))


def links_of(text: str) -> set[tuple[str, str]]:
    """``(kind, link)`` pairs of one note."""
    found = set()
    for match in YOUTUBE.finditer(text):
        found.add(("youtube", f"https://www.youtube.com/watch?v={match[1] or match[2]}"))
    for video in BARE_IDS:
        if video in text:
            found.add(("youtube", f"https://www.youtube.com/watch?v={video}"))
    for match in URL.finditer(text):
        url = clean(match[0])
        host = urlsplit(url).netloc
        for known in LINK_HOSTS:
            if host.endswith(known) and not url.endswith("t=N"):
                found.add((known.split(".")[0], url))
    return found


def cited(notes: Path, skip: Iterable[str] = ("recording-inventory.md",)) -> list[list[str]]:
    """Rows ``kind, url, notes`` over every Markdown file of ``notes``."""
    by_link: dict[tuple[str, str], list[str]] = {}
    for path in sorted(notes.glob("*.md")):
        if path.name in skip:
            continue
        for key in links_of(path.read_text(encoding="utf-8")):
            by_link.setdefault(key, []).append(path.stem)
    return [[kind, url, " ".join(names)] for (kind, url), names in sorted(by_link.items())]


def digest(path: Path) -> tuple[int, str]:
    data = path.read_bytes()
    return len(data), hashlib.sha256(data).hexdigest()


def file_rows(listing: str) -> list[list[str]]:
    """Rows ``set, page, url, bytes, sha256`` of a TSV ``set, page, url, path``."""
    rows = []
    for line in listing.splitlines():
        if line.strip():
            group, page, url, path = line.split("\t")
            size, sha = digest(Path(path))
            rows.append([group, clean(page), clean(url), str(size), sha])
    return sorted(rows)


def to_csv(header: Sequence[str], rows: Iterable[Sequence[str]]) -> str:
    out = io.StringIO()
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(header)
    writer.writerows(rows)
    return out.getvalue()


def verify(table: str, folder: Path) -> list[str]:
    """Problems of the files of ``folder`` against a ``files`` CSV (missing files are skipped)."""
    by_name = {p.name: p for p in folder.rglob("*") if p.is_file()}
    bad = []
    for row in csv.DictReader(io.StringIO(table)):
        name = unquote(row["url"].rsplit("/", 1)[-1])
        path = by_name.get(name) or by_name.get(name.replace(" ", "_"))
        if path and digest(path) != (int(row["bytes"]), row["sha256"]):
            bad.append(name)
    return bad


def main(argv: Sequence[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("links").add_argument("notes")
    sub.add_parser("files").add_argument("listing")
    p = sub.add_parser("verify")
    p.add_argument("table")
    p.add_argument("folder")
    ns = ap.parse_args(argv)
    if ns.cmd == "links":
        sys.stdout.write(to_csv(("kind", "url", "notes"), cited(Path(ns.notes))))
    elif ns.cmd == "files":
        rows = file_rows(Path(ns.listing).read_text())
        sys.stdout.write(to_csv(("set", "page", "url", "bytes", "sha256"), rows))
    else:
        bad = verify(Path(ns.table).read_text(), Path(ns.folder))
        print("mismatch: " + " ".join(bad) if bad else "ok")
        return 1 if bad else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
