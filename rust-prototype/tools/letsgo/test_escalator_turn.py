"""center-escalator-look (#927): the Centers' escalator is Red's house's stairs piece, a stairs DOWN in its own model (it lies below the floor, y -1.2
to 0), where the importer takes the stairs' entry as the HIGHEST edge (stairs_entry: `down`). The escalator goes UP, so the one a player steps on from is
the LOWEST edge: a hand row turns the piece a quarter more, so that edge looks south as the game lays the entry. The tracked tables are read in CI;
the model itself needs your own Let's Go files (FIRERED_LETSGO_ROMFS)."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
PROTO = os.path.dirname(os.path.dirname(HERE))
PIECE = "t001r01/t001r0102_00:floor_stairs_t001r0102_girl"


def corrections():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return [c for c in json.load(f)["corrections"] if c.get("piece") == PIECE]


def test_every_row_that_names_the_escalator_piece_turns_it_the_one_way():
    rows = corrections()
    assert {c["map"] for c in rows} >= {"CeruleanCity_PokemonCenter_1F", "VermilionCity_PokemonCenter_1F"}
    assert [c.get("quarter") for c in rows] == [1] * len(rows)


def test_the_lowest_edge_of_the_made_piece_looks_south():
    romfs = os.environ.get("FIRERED_LETSGO_ROMFS")
    if not romfs:
        import pytest
        pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
    import import_letsgo_rooms as r
    mdl = r.Model(romfs, "t001r01/t001r0102_00")
    bone = next(k for k, b in enumerate(mdl.m["bones"]) if b["name"] == "floor_stairs_t001r0102_girl")
    r.QUARTER.clear()
    r.QUARTER[(mdl.key, mdl.name(bone))] = 1
    r.TIDY[0] = False
    tris, e, q, _ = r.made(mdl, [bone], True)
    assert q == 1
    tris = r.turned(tris, q, ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2))
    pts = [t[2][0][v] for t in tris for v in t[1]]
    # The lowest edge of the piece (the vertices at its lowest height) lies south of its highest edge (the vertices at its highest): z grows south.
    y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
    low = [p[2] for p in pts if p[1] == y0]
    high = [p[2] for p in pts if p[1] == y1]
    assert sum(low) / len(low) > sum(high) / len(high)
