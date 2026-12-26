"""Over every place made for this game: whoever and whatever a layer lays stands on floor the maker laid, with nothing drawn as ground over it."""
import glob
import json
import os

import numpy as np
import pytest

import sight  # noqa: F401  (puts the folders anchors and unseen lie in on the path)
import anchors
import unseen

WORLD = os.environ.get("FIRERED_MADE_WORLD")
LAID = ("npc:", "sign:", "hidden:")
# ground drawn this far over the cell's own height covers a ball's foot (Mt. Ember's lay 0.5 over); higher is a wall, a roof or a crown
OVER = (0.25, 0.75)


def ground_over(triangles, x, z, height):
    """The height of a level face of `triangles` over the middle of (x, z) lying in OVER above `height`, or None."""
    if not len(triangles):
        return None
    p = np.array([x + 0.5, z + 0.5])
    a = triangles[:, 0, [0, 2]]
    u, v, q = triangles[:, 1, [0, 2]] - a, triangles[:, 2, [0, 2]] - a, p - a
    det = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    ok = np.abs(det) > 1e-9
    s = np.where(ok, (q[:, 0] * v[:, 1] - q[:, 1] * v[:, 0]) / np.where(ok, det, 1), -1)
    t = np.where(ok, (u[:, 0] * q[:, 1] - u[:, 1] * q[:, 0]) / np.where(ok, det, 1), -1)
    hit = ok & (s >= 0) & (t >= 0) & (s + t <= 1)
    if not hit.any():
        return None
    tri = triangles[hit]
    y = tri[:, 0, 1] + s[hit] * (tri[:, 1, 1] - tri[:, 0, 1]) + t[hit] * (tri[:, 2, 1] - tri[:, 0, 1])
    normal = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    level = np.abs(normal[:, 1]) > 0.7 * np.linalg.norm(normal, axis=1)
    over = y[level & (y > height + OVER[0]) & (y < height + OVER[1])]
    return float(over.max()) if len(over) else None


def held(zone, x, z):
    """Whether the maker's floor holds what is laid on (x, z): a walked or swum cell, or one read or talked to from such a cell straight across
    (a counter's width at most). In any layout of the floor: FireRed's script keeps him elsewhere in a layout that walls his cell."""
    return any(0 <= x + dx * far < zone["width"] and 0 <= z + dz * far < zone["height"] and cells[z + dz * far][x + dx * far] in ".~"
               for cells in [zone["cells"]] + [form["cells"] for form in zone.get("forms", {}).values()]
               for dx, dz in anchors.STEPS for far in (0, 1, 2))


def unheld(zone, layers, ground):
    """[(id, cell, why)] of those `layers` lay in the made `zone` whose cell the floor does not hold, or lies under drawn `ground`."""
    out = []
    for layer in layers:
        for ident, (x, z) in sorted(layer["cells"].items()):
            if not ident.startswith(LAID):
                continue
            if not held(zone, x, z):
                out.append((ident, (x, z), "no floor there"))
            elif not ident.startswith("sign:") and 0 <= x < zone["width"] and 0 <= z < zone["height"] and zone["cells"][z][x] == ".":
                height = zone["heights"][z][x] / 100 if "heights" in zone else 0.0
                if ground_over(ground, x, z, height) is not None:
                    out.append((ident, (x, z), "under drawn ground"))
    return out


def ground_of(world, name):
    """The faces the game draws as the place's ground: the model of its name (whoever left it there) and the pieces laid at the place's own
    zero. A thing stood on a cell (a chair, a tree to cut) is none, nor is water."""
    models = os.path.join(world, "models")
    parts = unseen.parts(os.path.join(models, name + ".glb")) if os.path.isfile(os.path.join(models, name + ".glb")) else []
    listed = os.path.join(models, name + ".json")
    if os.path.isfile(listed):
        with open(listed, encoding="utf-8") as f:
            for row in json.load(f)["pieces"]:
                if "gate" not in row and not any(row["at"]):
                    parts += [(part, unseen.stood(t, row)) for part, t in unseen.parts(os.path.join(world, row["model"]))]
    faces = [t for part, t in parts if len(t) and not any(k in part.lower() for k in ("sea", "water"))]
    return np.concatenate(faces) if faces else np.zeros((0, 3, 3))


def never_in_the_room(world):
    """{(place, id)}: the Trainer Tower's owner, whom every floor's script hides whenever he could be seen (sight.found skips him too)."""
    with open(os.path.join(world, "..", "..", "..", "data", "world.json"), encoding="utf-8") as f:
        return {(m["id"], "npc:%d" % n["local_id"]) for m in json.load(f)["maps"] for n in m.get("npcs", [])
                if str(n.get("graphics", "")).endswith("_TRAINER_TOWER_DUDE") and n.get("flag") == "FLAG_TEMP_6"}


FLIES = {("navel_rock_summit", "npc:1")}      # HO-OH: it comes down out of the sky by FireRed's own script, over cells with no floor


def made_places(world):
    layers, away = {}, never_in_the_room(world)
    for path in glob.glob(os.path.join(world, "layers", "*.json")):
        with open(path, encoding="utf-8") as f:
            written = json.load(f)
        for layer in [written] + written.get("also", []):
            layers.setdefault(layer["zone"], []).append(layer)
    for name, laid in sorted(layers.items()):
        path = os.path.join(world, "zones", "%s.json" % name)
        if not os.path.isfile(path):
            continue
        with open(path, encoding="utf-8") as f:
            zone = json.load(f)
        if zone.get("source"):
            continue
        seen = [dict(layer, cells={i: c for i, c in layer["cells"].items() if (layer.get("firered"), i) not in away}) for layer in laid]
        yield name, unheld(zone, seen, ground_of(world, name))


def test_one_on_no_floor_or_under_drawn_ground_is_found():
    zone = {"width": 6, "height": 1, "cells": ["..####"], "heights": [[0] * 6]}
    slab = lambda y: np.array([[[1, y, 0], [2, y, 0], [2, y, 1]], [[1, y, 0], [2, y, 1], [1, y, 1]]], float)
    layers = [{"cells": {"npc:1": [0, 0], "npc:2": [1, 0], "npc:3": [3, 0], "hidden:1,1": [5, 0], "warp:0,0": [5, 0]}}]
    assert unheld(zone, layers, slab(0.5)) == [("hidden:1,1", (5, 0), "no floor there"), ("npc:2", (1, 0), "under drawn ground")]
    assert unheld(zone, layers, slab(2.0)) == [("hidden:1,1", (5, 0), "no floor there")]
    assert unheld(dict(zone, forms={"dug_out": {"cells": ["......"]}}), layers, slab(2.0)) == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_nobody_in_a_made_place_stands_where_the_maker_s_floor_does_not_hold_him():
    lost = [(name, *row) for name, rows in made_places(WORLD) for row in rows if (name, row[0]) not in FLIES]
    assert not lost, "%d laid with no floor or under it: %s" % (len(lost), lost[:20])
