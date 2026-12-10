"""center-escalator-look (#927): an unreleased Center's escalator is Red's house's stairs piece, a stairs DOWN in its own model (it lies below the
floor, y -1.2 to 0), where the importer takes the stairs' entry as the HIGHEST edge (stairs_entry: `down`). The escalator goes UP, so the one a
player steps on from is the LOWEST edge: a hand row of that Center turns the piece a quarter more, so that edge faces south in the piece's own
frame, as the stairs' entry is laid (the room plan then sets the side it lies on). The turn is that map's alone: Red's house 2F and the
released Cerulean Center, whose plans are pinned (room-plans-released.json), keep the turn they shipped. The tracked tables are read in CI; the
model itself needs your own Let's Go files (FIRERED_LETSGO_ROMFS)."""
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


def test_only_an_unreleased_centers_row_turns_the_escalator_piece():
    rows = corrections()
    with open(os.path.join(PROTO, "room-plans-released.json"), encoding="utf-8") as f:
        released = set(json.load(f)["rooms"])
    turned = {c["map"] for c in rows if c.get("quarter")}
    assert turned == {"VermilionCity_PokemonCenter_1F"}, turned
    assert not turned & released, "a released room keeps its shipped plan and its pieces' turns"
    assert [c.get("quarter") for c in rows if c["map"] in turned] == [1]


def test_the_turn_is_that_maps_alone_and_turns_the_lowest_edge_to_the_south():
    romfs = os.environ.get("FIRERED_LETSGO_ROMFS")
    if not romfs:
        import pytest
        pytest.skip("FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
    import import_letsgo_rooms as r
    mdl = r.Model(romfs, "t001r01/t001r0102_00")
    bone = next(k for k, b in enumerate(mdl.m["bones"]) if b["name"] == "floor_stairs_t001r0102_girl")
    r.QUARTER.clear()
    r.TIDY[0] = False
    r.ROOM[0] = None
    natural = r.made(mdl, [bone], True)[2]
    r.QUARTER[("VermilionCity_PokemonCenter_1F", mdl.key, mdl.name(bone))] = 1
    for other in ("PalletTown_PlayersHouse_2F", "CeruleanCity_PokemonCenter_1F"):
        mdl.made_cache.clear()
        r.ROOM[0] = other
        assert r.made(mdl, [bone], True)[2] == natural, f"{other} keeps the turn it shipped with"
    mdl.made_cache.clear()
    r.ROOM[0] = "VermilionCity_PokemonCenter_1F"
    tris, e, q, _ = r.made(mdl, [bone], True)
    assert q == 1 and q != natural
    tris = r.turned(tris, q, ((e[0][0] + e[0][1]) / 2, (e[2][0] + e[2][1]) / 2))
    pts = [t[2][0][v] for t in tris for v in t[1]]
    # The lowest edge of the piece (the vertices at its lowest height) lies south of its highest edge (the vertices at its highest): z grows south.
    y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
    low = [p[2] for p in pts if p[1] == y0]
    high = [p[2] for p in pts if p[1] == y1]
    assert sum(low) / len(low) > sum(high) / len(high)
