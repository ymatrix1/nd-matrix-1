"""Tests of the pure helpers of `arm_piano_family_field.py` (no firmware needed)."""

import struct

import arm_piano_family_field as ff


def test_major_version_reads_the_header_word():
    header = bytes(0x14) + struct.pack("<I", 610)
    assert ff.major_version(header) == 6


def test_the_family_splits_above_version_five():
    assert (ff.family_modes(5), ff.family_modes(6)) == (3, 5)


def test_only_electric_npno_members_are_listed():
    names = ["Piano/Electric/B.npno", "Piano/Grand/G.npno", "Piano/Electric/A.npno", "x.ns4p"]
    assert ff.electric_members(names) == ["Piano/Electric/A.npno", "Piano/Electric/B.npno"]
