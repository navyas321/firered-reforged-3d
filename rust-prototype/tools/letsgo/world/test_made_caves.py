"""The made caves' walls, read from a made world (no game, no picture): FIRERED_MADE_WORLD names its `world` folder, else the tests skip.
The wall is the made ground's own slope (made_ground.faces, a cave's course): nothing of it is under a walk, nothing is torn, every inside
corner has its two sides, the rim lies on every crest and no boulder of the tops stands near a walk."""
import glob
import json
import math
import os
import struct

import pytest

import made_ground

WORLD = os.environ.get("FIRERED_MADE_WORLD")
STRIDE = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}
COUNT = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
RIM_UP = -0.04      # the rim's own third set is over this; the rock below it is (-0.05, 0)
BOULDER_STEPS = 3


def triangles(path):
    """[(material's name, its three points, their third set)] of a glb."""
    with open(path, "rb") as f:
        data = f.read()
    length = struct.unpack("<I", data[12:16])[0]
    doc, blob = json.loads(data[20:20 + length]), data[28 + length:]

    def read(i):
        a = doc["accessors"][i]
        view = doc["bufferViews"][a["bufferView"]]
        n, code = COUNT[a["type"]], STRIDE[a["componentType"]]
        step = view.get("byteStride") or n * struct.calcsize(code)
        first = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        return [struct.unpack_from("<%d%s" % (n, code), blob, first + k * step) for k in range(a["count"])]

    out = []
    for mesh in doc["meshes"]:
        for part in mesh["primitives"]:
            points = read(part["attributes"]["POSITION"])
            third = read(part["attributes"]["_UV2"]) if "_UV2" in part["attributes"] else [(0.0, 0.0)] * len(points)
            order = [i[0] for i in read(part["indices"])]
            name = doc["materials"][part["material"]]["name"]
            out += [(name, [points[i] for i in order[k:k + 3]], [third[i] for i in order[k:k + 3]]) for k in range(0, len(order), 3)]
    return out


def area(a, b, c):
    u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
    return math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]) / 2


def faults(zone, tris, pieces):
    """What is wrong with one cave's wall: -> {"under": [...], "torn": [...], "corner": [...], "rim": [...], "boulder": [...]}."""
    zone = made_ground.closed(zone)      # a walked pocket walled in by rock is rock
    cells = zone["cells"]
    high = zone.get("heights") or [[0] * len(row) for row in cells]
    inside = lambda x, z: 0 <= z < len(cells) and 0 <= x < len(cells[z])
    walked = lambda x, z: inside(x, z) and cells[z][x] != "#"
    edge = made_ground.summit_edge(zone)      # past a summit's last floor the flank falls on purpose: no wall to rise there
    shut = lambda x, z: inside(x, z) and cells[z][x] == "#" and (edge is None or z <= edge)
    out = {"under": [], "torn": [], "corner": [], "rim": [], "boulder": []}
    top, at = {}, {}
    for name, points, third in tris:
        # a side that comes to a point has two corners in one: no torn triangle. Three different corners on one line is one.
        if min(math.dist(a, b) for a, b in zip(points, points[1:] + points[:1])) > 1e-3 and area(*points) < 1e-6:
            out["torn"].append(points)
        cell = (math.floor(sum(p[0] for p in points) / 3), math.floor(sum(p[2] for p in points) / 3))
        top[cell] = max(top.get(cell, -1e9), max(p[1] for p in points))
        for p in points:
            at.setdefault((round(p[0], 2), round(p[2], 2)), []).append((p, points))
        if name.startswith("edge_"):
            high_of = max(p[1] for p in points)
            if any(abs(p[1] - high_of) < 1e-3 and u[0] <= RIM_UP for p, u in zip(points, third)):
                out["rim"].append(points)
    wet = {tuple(c) for c in [*zone.get("pools", ()), *zone.get("fall_shut", ())]}
    # a shut cell a rock stands in is floor under that rock: no wall's corner there (make_zone.mounds: FireRed's boulders)
    rocks = {(math.floor(p["at"][0]), math.floor(p["at"][2])) for p in pieces
             if p.get("dress") is None and p["at"][1] <= 0.8 + max(max(row) for row in high) / 100}
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            if c in "# ":      # a blank cell holds nothing (FORM.md)
                continue
            floor = high[z][x] / 100
            for a, b in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)):
                if shut(a, b) and (a, b) in top and top[a, b] < floor - 0.05:
                    out["under"].append(((a, b), floor, top[a, b]))
            if c == "~":
                continue
            for dx, dz in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
                if not (shut(x + dx, z) and shut(x, z + dz) and shut(x + dx, z + dz)):
                    continue
                beside = [(x + dx, z), (x, z + dz), (x + dx, z + dz)]
                if wet.intersection(beside):      # a pool or a fall: water, no wall
                    continue
                if rocks.intersection(beside):
                    continue
                rise = [high[b][a] / 100 - floor for a, b in beside if 0 <= b < len(high) and 0 <= a < len(high[b])]
                if rise and max(rise) < 0.05 and min(rise) < -0.05:      # a ledge's corner: the rock only falls away
                    continue
                corner = (x + (dx > 0), z + (dz > 0))
                here = at.get(corner, [])
                feet = [p[1] for p, _ in here]
                if not feet:
                    out["corner"].append(corner)
                    continue
                foot = min(feet, key=lambda y: abs(y - floor))
                sides = {(round(q[0] - corner[0], 2), round(q[2] - corner[1], 2)) for p, tri in here if abs(p[1] - foot) < 0.01 for q in tri if q[1] > p[1] + 0.1}
                if len(sides) < 2:
                    out["corner"].append(corner)
    walks = [(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c != "#"]
    for p in pieces:
        x, y, z = p["at"]
        cell = (math.floor(x), math.floor(z))
        # a lone shut cell's own rock stands at the floor; a top's boulder stands on the rock, sunk a little into it
        if p.get("dress") is None and shut(*cell) and y > high[cell[1]][cell[0]] / 100 + 0.8 and min(abs(cell[0] - a) + abs(cell[1] - b) for a, b in walks) < BOULDER_STEPS:
            out["boulder"].append(cell)
    return out


def caves(world):
    """(zone, its wall's triangles, its pieces) of each made cave that wears the course's rim."""
    for path in sorted(glob.glob(os.path.join(world, "zones", "*.json"))):
        with open(path, encoding="utf-8") as f:
            zone = json.load(f)
        if zone.get("kind") != "cave" or zone.get("source"):
            continue
        with open(os.path.join(world, "models", zone["zone"] + ".json"), encoding="utf-8") as f:
            pieces = json.load(f)["pieces"]
        wall = [p for p in pieces if p.get("dress") == "wall"]
        tris = triangles(os.path.join(world, wall[0]["model"])) if wall else []
        if any(name.startswith("edge_") and any(u[0] > RIM_UP for u in third) for name, _, third in tris):
            yield zone, tris, pieces


def test_a_torn_wall_is_found():
    """The reader on a made-up wall: a line of three corners is torn, a side come to a point is not."""
    zone = {"zone": "a", "cells": ["##", "#."], "heights": [[0, 0], [0, 0]]}
    line = ("wall", [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (2.0, 0.0, 0.0)], [(0, 0)] * 3)
    point = ("wall", [(0.0, 0.0, 0.0), (1.0, 1.0, 0.0), (1.0, 1.0, 0.0)], [(0, 0)] * 3)
    low = ("edge_wall", [(0.0, 0.0, 0.0), (0.0, 1.0, 0.0), (1.0, 1.0, 0.0)], [(-0.05, 0.0)] * 3)
    got = faults(zone, [line, point, low], [{"at": [0.5, 1.9, 0.5]}])
    assert len(got["torn"]) == 1 and len(got["rim"]) == 1 and got["boulder"] == [(0, 0)] and got["corner"] == [(1, 1)]


def test_a_summit_s_falling_flank_and_the_void_are_no_torn_wall():
    """Navel Rock's summit: the mountain's flank falls south of the last floor on purpose (made_ground.summit_edge) and a blank cell
    holds nothing, so neither is rock lying under a floor or a corner the rock must rise at."""
    zone = {"zone": "s", "kind": "cave", "sky": True, "cells": [".. #", "####"], "heights": [[0] * 4] * 2}
    down = [("wall", [(x, -1.0, 1.0), (x + 1.0, -1.0, 1.0), (x + 1.0, -1.0, 2.0)], [(0, 0)] * 3) for x in range(4)]
    got = faults(zone, down, [])
    assert got["under"] == [] and got["corner"] == []
    assert faults(dict(zone, sky=False), down, [])["under"], "a cave of rock keeps its wall up"


def test_water_and_a_drop_are_no_torn_corner():
    """Ember Spa's pools and fall, and the Summit Path's ledge: no wall rises beside water or over lower rock."""
    zone = {"zone": "a", "cells": ["##", "#."], "heights": [[0, 0], [0, 0]]}
    assert faults(dict(zone, pools=[[0, 0]]), [], [])["corner"] == []
    assert faults(dict(zone, fall_shut=[[1, 0]]), [], [])["corner"] == []
    assert faults(dict(zone, heights=[[400, 0], [0, 400]]), [], [])["corner"] == []
    assert faults(dict(zone, heights=[[500, 0], [0, 400]]), [], [])["corner"] == [(1, 1)], "rock that rises has its wall"


def test_a_rock_s_cell_and_a_side_come_to_a_point_are_no_fault():
    zone = {"zone": "a", "cells": ["##", "#."], "heights": [[0, 0], [0, 0]]}
    assert faults(zone, [], [])["corner"] == [(1, 1)]
    assert faults(zone, [], [{"at": [0.5, -1.0, 1.5]}])["corner"] == [], "a boulder stands there"
    point = ("wall", [(27.487499, 5.6562, 7.5), (27.5, 5.6562, 7.5313), (27.5, 5.6562, 7.5312)], [(0, 0)] * 3)
    assert faults(zone, [point], [])["torn"] == []


@pytest.mark.skipif(not WORLD, reason="FIRERED_MADE_WORLD names no made world")
def test_every_made_cave_s_wall_is_whole():
    found, bad = 0, {}
    for zone, tris, pieces in caves(WORLD):
        found += 1
        got = {k: len(v) for k, v in faults(zone, tris, pieces).items() if v}
        if got:
            bad[zone["zone"]] = got
    assert found >= 61 and not bad, "%d caves read; %s" % (found, bad)
