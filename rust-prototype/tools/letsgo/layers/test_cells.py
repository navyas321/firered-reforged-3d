import os

import pytest

import cells
from test_things import place, zone

WORLD = os.environ.get("FIRERED_MADE_WORLD")


def test_a_cell_is_counted_by_what_it_does_on_the_made_world():
    a = place("a", ["....", "####"], behaviors=[0x02, 0x13, 0, 0, 0x81, 0, 0x81, 0], encounter_types=[1, 0, 0, 0, 0, 0, 0, 0], source="MadeTown_2F", warps=[{"at": [3, 0], "map": "b"}])
    layers = [{"zone": "z", "firered": "a", "cells": {}, "acts": [{"cell": [0, 1], "behavior": 0x81}], "grass": [[0, 0]]}]
    tables = {"made_town_2f": {"land": {"slots": [{"species": "Pidgey"}]}}}
    zones = {"z": dict(zone(["....", "####"]), source="x")}
    got = {r[0]: (r[2], r[3], cells.state(r[0], r[2], r[3])) for r in cells.census({"a": a}, zones, layers, tables)}
    assert got == {"tall grass": (1, 1, "carried"), "waterfall": (1, 0, "missing"), "A: bookshelf": (2, 1, "short"), "wild: grass or cave floor": (1, 1, "carried")}


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_nothing_firered_s_cells_do_is_dropped_from_the_made_world():
    lost = [r for r in cells.all_of(WORLD, os.path.join(WORLD, "..", "..", "..", "data")) if cells.state(r[0], r[2], r[3]) != "carried"]
    assert not lost, "%d of FireRed's cells: %s" % (len(lost), lost[:20])
