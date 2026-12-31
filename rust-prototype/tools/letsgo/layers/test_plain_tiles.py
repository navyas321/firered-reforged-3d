"""D-2117: in the places the world adds, a metatile that falls to the plain floor or wall is one a row here says is plain on purpose, else it
is a thing of FireRed's that nothing draws (R15). The rows: plain_tiles.json {"plain": {tileset: {tile number: why, three words}},
"owed": the same for a kind another seat is writing, its name in the why}."""
import glob
import json
import os

import pytest

import wall_kinds
from added import make

HERE = os.path.dirname(__file__)
# drawn by the thing on them, with tests of their own: the strength button and the boulder's hole (made_furniture), the spinning
# arrows and their stop tiles (the arrow rows)
BY_RULE = {0x20, 0x66, 0x54, 0x55, 0x56, 0x57, 0x58}


def rows():
    with open(os.path.join(HERE, "plain_tiles.json"), encoding="utf-8") as f:
        return json.load(f)


def falls(zone, place):
    """{(tileset, tile number)} of `place`'s cells that its made `zone` draws with the plain floor or wall and no rule of ours reads."""
    plain = {"cave": "cave", "route": "grass", "town": "grass"}.get(zone["kind"], "ground")
    boulders = {(x + i, z + k) for x, z, wide, deep in zone.get("boulders", ()) for i in range(wide) for k in range(deep)}
    marked = {(x, z) for x, z, _ in make.marks_of(place)}
    things = {tuple(o["at"]) for key in ("npcs", "signs", "hidden_items", "props", "warps") for o in place.get(key) or () if "at" in o}
    out = set()
    for z in range(zone["height"]):
        for x in range(zone["width"]):
            i = z * zone["width"] + x
            number = place["cells"][i] & 0x3FF
            tileset = place["tilesets"][int(number >= 640)]
            shut = zone["cells"][z][x]
            if shut in " ~" or (x, z) in marked or (x, z) in boulders or (tileset, number) in wall_kinds.STONES:
                continue
            if shut == "#":
                letter = zone["walls"][z][x] if "walls" in zone else None
                rock = letter == "r" and number not in (place.get("stone_metatiles") or ()) and wall_kinds.LOOKED_AT.get((tileset, number)) != "r"
                if rock or (letter is None and (x, z) not in things and not place["behaviors"][i]):
                    out.add((tileset, number))
            elif (zone.get("floor_kinds", {}).get(zone["floor"][z][x], "?") == plain and place["behaviors"][i] not in BY_RULE
                  and place["tiles"][z][x] == "." and (x, z) not in things):
                out.add((tileset, number))
    return out


def unsaid(found, said):
    return sorted("%s 0x%X" % (tileset, number) for tileset, number in found
                  if "0x%X" % number not in said["plain"].get(tileset, {}) and "0x%X" % number not in said["owed"].get(tileset, {}))


def test_every_row_says_why_in_three_words():
    said = rows()
    for part in ("plain", "owed"):
        for tileset, tiles in said[part].items():
            for number, why in tiles.items():
                assert int(number, 16) < 1024 and len(why.split()) == 3, (part, tileset, number, why)


@pytest.mark.skipif(not os.environ.get("FIRERED_MADE_WORLD"), reason="FIRERED_MADE_WORLD names no made world")
def test_no_tile_of_an_added_place_falls_to_the_plain_floor_or_wall_without_a_row():
    world = os.environ["FIRERED_MADE_WORLD"]
    path = os.path.join(HERE, "..", "..", "..", "data", "world.json")
    if not os.path.isfile(path):
        pytest.skip("no data/world.json in this tree")
    with open(path, encoding="utf-8") as f:
        places = {m["id"]: m for m in json.load(f)["maps"]}
    found = set()
    for name in glob.glob(os.path.join(world, "zones", "*.json")):
        with open(name, encoding="utf-8") as f:
            zone = json.load(f)
        place = places.get(os.path.basename(name)[:-5])
        if place and not zone.get("source"):
            found |= falls(zone, place)
    assert unsaid(found, rows()) == []
