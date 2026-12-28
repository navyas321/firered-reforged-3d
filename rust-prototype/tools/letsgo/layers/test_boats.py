"""Every boat FireRed stands at a harbour, on the made world: it lies on water wherever it is seen, and a walk that boards it ends beside it."""
import json
import os

import pytest

import walks

WORLD = os.environ.get("FIRERED_MADE_WORLD")
STEP = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}


def read(*path):
    with open(os.path.join(*path), encoding="utf-8") as f:
        return json.load(f)


def water(zone, cell):
    """Whether the zone's cell is water, or a joined zone's where it lies off the zone's own grid."""
    x, z = cell
    if 0 <= z < len(zone["cells"]) and 0 <= x < len(zone["cells"][z]):
        return zone["cells"][z][x] == "~"
    for join in zone["joins"]:
        other = read(WORLD, "zones", join["to"] + ".json")["cells"]
        a, b = x - join["offset"][0], z - join["offset"][1]
        if 0 <= b < len(other) and 0 <= a < len(other[b]):
            return other[b][a] == "~"
    return False


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_harbour_s_boat_lies_on_water_and_is_boarded_from_beside_it():
    data = os.path.join(WORLD, "..", "..", "..", "data")
    maps = {m["id"]: m for m in read(data, "world.json")["maps"]}
    field = read(data, "field.json")
    harbours, wrong = set(), []
    for name in sorted(os.listdir(os.path.join(WORLD, "layers"))):
        file = read(WORLD, "layers", name)
        for layer in [file] + file.get("also", []):
            place = maps.get(layer.get("firered"), {})
            boats = [n["local_id"] for n in place.get("npcs", []) if str(n.get("graphics", "")).endswith("SEAGALLOP")]
            if not boats:
                continue
            harbours.add(layer["firered"])
            zone = read(WORLD, "zones", layer["zone"] + ".json")
            named = {(n[0], n[1]): (n[2], n[3]) for n in layer["named"]}
            found = walks.read(place, field)
            lies = set()
            for boat in boats:
                # where scripts set it and sail it from, it is seen at the end of that sail; else where it stands
                sails = [w for w in found.walks if w["actor"] == boat]
                for sail in sails:
                    steps = [STEP[s] for s in sail["steps"]]
                    for start in [tuple(s) for s, _ in sail["ends"] if tuple(s) in named]:      # the cells a script sets it on
                        x, z = named[start]
                        lies.add((x + sum(d[0] for d in steps), z + sum(d[1] for d in steps)))
                if not sails:
                    lies.add(tuple(layer["cells"]["npc:%d" % boat]))
            assert lies, layer["firered"]
            wrong += ["%s: the boat at %s is not on water" % (layer["firered"], at) for at in sorted(lies) if not water(zone, at)]
            for walk in layer.get("walks", []):
                if "BoardBoat" in walk["label"]:
                    wrong += ["%s: %s ends at %s, not beside the boat %s" % (layer["firered"], walk["label"], end["to"], sorted(lies)) for end in walk["ends"]
                              # (the ferry is 4 cells long, so where the sea is off a beach its middle is out from the boarding cell: up to 2 cells beyond its
                              # half length, BUG-5e1a7b96)
                              if not any(1 <= abs(end["to"][0] - x) <= 4 and abs(end["to"][1] - z) <= 1 for x, z in lies)]
    assert len(harbours) == 10, sorted(harbours)
    assert not wrong, "\n".join(sorted(set(wrong)))


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_bill_waits_a_cell_ahead_of_red_at_cinnabar_s_center():
    """FireRed sets BILL at (15, 12), one right of where RED steps out of the Center, and both walk right: BILL a cell ahead, RED into the
    cells he leaves. Laid a cell lower, BILL's way went up through RED's next step."""
    layer = next(x for x in (lambda f: [f] + f.get("also", []))(read(WORLD, "layers", "town009.json")) if x["firered"] == "cinnabar_island")
    door = layer["cells"]["warp:14,11"]
    bill = next(n[2:] for n in layer["named"] if n[:2] == [15, 12])
    assert bill == [door[0] + 1, door[1]]
    walk = next(w for w in layer["walks"] if w["actor"] == 3 and w["label"] == "CinnabarIsland_Movement_ApproachShore")
    assert bill in [e["from"] for e in walk["ends"]]

