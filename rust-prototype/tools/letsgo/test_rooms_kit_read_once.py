"""A kit model of the field kit (buildmodel.gfpak, 11 MB) was found by reading the whole pack and parsing its models one after another, for
every kit model a room uses and again for the list of names. The pack is read ONCE per process, each model's first bone is indexed once, and
a kit model is parsed from its own entry. A made-up pack: gfpak.read and gfbmdl.load are recorders.
usage: python -m pytest tools/letsgo/test_rooms_kit_read_once.py
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gfbmdl  # noqa: E402
import gfpak  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402

MAGIC = b"\x20\x00\x00\x00"
PACK = [(0, MAGIC + b"boulder"), (1, b"BNTX-a-picture"), (2, MAGIC + b"tree"), (3, MAGIC + b"boulder-again"), (4, MAGIC + b"rock")]
FIRST_BONE = {MAGIC + b"boulder": "rock_smash", MAGIC + b"tree": "cut_tree", MAGIC + b"boulder-again": "rock_smash", MAGIC + b"rock": "strength_rock"}


def run(fn):
    reads, loads = [], []
    real = (gfpak.read, gfbmdl.load)
    gfpak.read = lambda path: reads.append(path) or PACK
    gfbmdl.load = lambda d: loads.append(d) or {"bones": [{"name": FIRST_BONE[d]}], "own": d}
    rooms._KIT_PACKS.clear()
    try:
        return fn(reads, loads)
    finally:
        gfpak.read, gfbmdl.load = real
        rooms._KIT_PACKS.clear()


def test_two_rooms_with_kit_models_read_the_pack_once_and_parse_each_model_from_its_own_entry():
    def go(reads, loads):
        first = rooms.kit_model("romfs", "cut_tree")
        after_first = len(loads)
        second = rooms.kit_model("romfs", "strength_rock")
        names = rooms.kit_model_names("romfs")
        return first, second, names, reads, loads, after_first
    first, second, names, reads, loads, after_first = run(go)
    assert len(reads) == 1, reads                       # today: every call reads the whole pack
    assert len(loads) == after_first + 1 + 0, loads      # the second room's model costs one parse (its own entry), the names none
    assert first["own"] == MAGIC + b"tree" and second["own"] == MAGIC + b"rock"
    assert names == {"rock_smash", "cut_tree", "strength_rock"}


def test_the_model_found_is_the_first_whose_first_bone_has_the_name_and_a_missing_one_is_a_key_error():
    import pytest

    def go(reads, loads):
        a = rooms.kit_model("romfs", "rock_smash")
        with pytest.raises(KeyError):
            rooms.kit_model("romfs", "nothing")
        return a
    assert run(go)["own"] == MAGIC + b"boulder"      # not the later model of the same name
    # two parses of one kit model are two dicts (a room's model edits its own)
    def twice(reads, loads):
        return rooms.kit_model("romfs", "cut_tree") is not rooms.kit_model("romfs", "cut_tree")
    assert run(twice)
