import json

import lle_full_census as fc
import score_cache


def row(tmp_path, name="w1", program=b"prog"):
    d = tmp_path / name
    d.mkdir(exist_ok=True)
    (d / "p.ns4p").write_bytes(program)
    (d / "d.ns4p").write_bytes(program + b"-dry")
    (d / "s.nsmp4").write_bytes(b"sample")
    return {
        "slug": "a",
        "engines": ["sample"],
        "program": str(d / "p.ns4p"),
        "dry_program": str(d / "d.ns4p"),
        "sample": str(d / "s.nsmp4"),
        "layer_samples": {"1": str(d / "s.nsmp4")},
    }


def test_the_key_follows_content_not_paths(tmp_path):
    a = score_cache.key(row(tmp_path, "w1"), "wet", "stamp", {})
    assert score_cache.key(row(tmp_path, "w2"), "wet", "stamp", {}) == a
    assert score_cache.key(row(tmp_path, "w3", b"other"), "wet", "stamp", {}) != a
    assert score_cache.key(row(tmp_path), "dry", "stamp", {}) != a
    assert score_cache.key(row(tmp_path), "wet", "new oracle", {}) != a
    assert score_cache.key(row(tmp_path), "wet", "stamp", {"NS4_LLE_SY_LAYERS": "1"}) != a
    assert score_cache.key(row(tmp_path), "wet", "stamp", {"HOME": "/x"}) == a


def test_by_content_hashes_files_also_behind_a_layer(tmp_path):
    f = tmp_path / "f"
    f.write_bytes(b"x")
    digest = score_cache.file_hash(f)
    assert score_cache.by_content(str(f)) == digest
    assert score_cache.by_content(f"2={f}") == f"2={digest}"
    assert score_cache.by_content("--ticks") == "--ticks"


def test_store_then_fetch_and_a_miss_removes_the_stale_render(tmp_path):
    cache, one, two = tmp_path / "cache", tmp_path / "one", tmp_path / "two"
    wav, status = fc.paths(one, "a", "wet")
    wav.parent.mkdir(parents=True)
    wav.write_bytes(b"audio")
    status.write_text(json.dumps({"rc": 0}))
    score_cache.store(cache, "ab12", one, "a", "wet")
    assert score_cache.fetch(cache, "ab12", two, "a", "wet")
    assert fc.paths(two, "a", "wet")[0].read_bytes() == b"audio"
    assert not score_cache.fetch(cache, "cd34", two, "a", "wet")
    assert not fc.paths(two, "a", "wet")[0].exists()
