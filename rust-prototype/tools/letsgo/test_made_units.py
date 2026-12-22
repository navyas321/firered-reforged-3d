"""BUG-ed97c4ce, BUG-57c4942e: the orange units and the fish tanks have makers of their own, never another kind's part."""
import json
import os

import import_letsgo_rooms as R

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def test_the_two_kinds_are_made_and_ask_no_part(tmp_path):
    with open(os.path.join(PROTO, "room-kinds.json"), encoding="utf-8") as f:
        table = json.load(f)
    for kind, how in (("conveyor unit", "conveyor"), ("fish tank", "fish_tank")):
        info = table["kinds"][kind]
        assert (info["class"], info["made"], info["letsgo"]) == ("piece", how, []), info
        assert how in R.MADE_KINDS
        R.MAKERS[how](str(tmp_path / (how + ".glb")), 2.0, 2.0)
