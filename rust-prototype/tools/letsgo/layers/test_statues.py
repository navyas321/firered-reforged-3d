"""Every statue one presses is pressed: its sign lies on the statue's own cell, and that cell is shut (the made world)."""
import os

import pytest

import anchors
import things

WORLD = os.environ.get("FIRERED_MADE_WORLD")


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_statue_s_sign_lies_on_a_shut_cell_with_floor_before_it():
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = []
    for layer in layers:
        zone = zones[layer["zone"]]
        floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        for sign in maps[layer["firered"]].get("signs", []):
            cell = layer["cells"].get("sign:%d,%d" % tuple(sign["at"]))
            if cell is None or not str(sign.get("script", "")).endswith(("EventScript_Statue", "EventScript_GymStatue")):
                continue
            x, z = cell
            if (x, z) in floor or not floor & {(x + 1, z), (x - 1, z), (x, z + 1)}:
                bad.append((layer["firered"], sign["at"], tuple(cell)))
    assert not bad, "%d: %s" % (len(bad), bad)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_room_s_sign_of_a_thing_lies_on_the_floor_before_its_piece():
    """FireRed reads it on the thing's own cell (anchors.on_pieces): a room's sign FireRed puts on a shut cell, walked here with a shut cell
    north of it, stands before its piece instead of on it."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = []
    for layer in layers:
        place, zone = maps.get(layer["firered"], {}), zones[layer["zone"]]
        if not place.get("indoor"):
            continue
        floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        held = {tuple(c) for c in layer["cells"].values()}
        width = len(place["tiles"][0])
        for sign in place.get("signs", []):
            cell = layer["cells"].get("sign:%d,%d" % tuple(sign["at"]))
            i = sign["at"][1] * width + sign["at"][0]
            if cell is None or sign.get("facing", "north") != "north" or not (place["cells"][i] >> 10) & 3 or place["behaviors"][i] == anchors.COUNTER:
                continue
            x, z = cell
            if (x, z) in floor and (x, z - 1) not in floor and zone["cells"][z - 1][x] == "#" and (x, z - 1) not in held:
                bad.append((layer["firered"], tuple(sign["at"]), (x, z)))
    assert not bad, "%d: %s" % (len(bad), bad)


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_no_outdoor_sign_s_board_is_walked():
    """anchors.posts_shut: FireRed shuts the sign's cell and Let's Go marks its board on ours; a gate's and a door's cells open and shut."""
    _, maps, zones, layers = things.read(WORLD, os.path.join(WORLD, "..", "..", "..", "data"))
    bad = []
    for layer in layers:
        place, zone = maps.get(layer["firered"], {}), zones[layer["zone"]]
        if not place.get("tiles") or place.get("indoor"):
            continue
        floor = {(x, z) for z, row in enumerate(zone["cells"]) for x, c in enumerate(row) if c == "."} | {tuple(c) for c in layer.get("open", [])}
        floor -= {tuple(b["cell"]) for b in layer.get("blocked", [])}
        held = {tuple(c) for g in layer.get("gates", []) for c in g["cells"]} | {tuple(v) for k, v in layer["cells"].items() if k.startswith("warp:")}
        talk = {tuple(s["cell"]) for s in zone["spots"] if s["kind"] == "a"}
        bad += [(layer["firered"], c) for c in anchors.posts_shut(place, layer["cells"], floor, talk, held)]
    assert not bad, "%d: %s" % (len(bad), bad)
