import score_mem


def test_available_memory_is_read_from_meminfo(tmp_path):
    f = tmp_path / "meminfo"
    f.write_text("MemTotal: 1 kB\nMemAvailable:    8388608 kB\n")
    assert score_mem.available_gb(f) == 8.0
    assert score_mem.available_gb(tmp_path / "absent") is None


def test_jobs_are_lowered_to_what_fits_and_never_below_one():
    assert score_mem.fit(8, 4.0, 14.0) == 3
    assert score_mem.fit(2, 4.0, 64.0) == 2
    assert score_mem.fit(8, 4.0, 1.0) == 1
    assert score_mem.fit(8, 4.0, None) == 8
