"""No person of FireRed's stands through a chair or a table of an added room (BUG-5e1a7c3d). FireRed seats one on a chair's cell, our
people have no sitting pose, so they take the free floor beside it, behind the chair first: they still face what FireRed has them face."""
import json
import os
import re

import anchors

DRESS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "world", "dress.json")
SEAT, TABLE = re.compile("chair|stool|sofa|bench"), re.compile("table|desk")
# FireRed has no seated movement: one sits when the metatile under him is a seat's (seat_metatiles.json). The layers say who (`seat_sitters`);
# SITS turns it on once the game sits them ("sits", and they keep their seats). Off: they stand beside (D-2128).
SITS = False
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "seat_metatiles.json"), encoding="utf-8") as _f:
    SEAT_TILES = {name: frozenset(ids) for name, ids in json.load(_f)["seats"].items()}
WAYS = {"LEFT": (-1, 0), "RIGHT": (1, 0), "UP": (0, -1), "DOWN": (0, 1)}
# (a Pokemon doll, a ball and a clipboard lie on a table by FireRed's own design)
ON_TOP = anchors.THINGS + anchors.OBSTACLES + ("SEEL", "PIKACHU", "PSYDUCK", "MEOWTH", "CHANSEY", "DOLL", "CLIPBOARD")


def _furnished():
    with open(DRESS, encoding="utf-8") as f:
        return json.load(f).get("furnished", {})


def rows_named():
    return sorted(_furnished())


def rows_of(name):
    """dress.json's furniture rows of the added room `name`."""
    table = _furnished()
    rows = table.get(name, [])
    return table[rows] if isinstance(rows, str) else rows      # a room FireRed draws on another's layout


def person(npc):
    return not str(npc.get("graphics", "")).endswith(ON_TOP)


def sitters(place):
    """The events of `place`'s people who stand on a seat's metatile."""
    width = len(place["tiles"][0]) if place.get("tiles") else 0
    out = []
    if "tilesets" not in place:      # a made-up place of a test
        return out
    for npc in place.get("npcs", []):
        x, z = npc["at"]
        tile = place["cells"][z * width + x] & 0x3FF
        name = place["tilesets"][0 if tile < 640 else 1]
        if tile in SEAT_TILES.get(name, ()):
            out.append("npc:%d" % npc["local_id"])
    return out


def seat_cells(rows, grid):
    """The cells the rows' seats stand on, and their tables' shut ones (the walked front of a table's box is the floor before it). `grid`:
    the zone's cell rows; None: every cell of a seat alone."""
    out = set()
    for row in rows:
        name = str(row.get("part", row.get("rule", "")))
        seat, table = SEAT.search(name), TABLE.search(name)
        x, z, w, d = row["cells"]
        for cz in range(z, z + d):
            for cx in range(x, x + w):
                if seat or table and grid and grid[cz][cx] == "#":
                    out.add((cx, cz))
    return out


def clear(npcs, rows, grid, cells, keep=()):
    """Move each of the people `npcs` who stands in a seat or a table of `rows` onto free floor beside it; `cells`: {event: cell}, moved
    in place, those of `keep` left in their seats. -> the events moved."""
    taken_seats = seat_cells(rows, grid)
    moved = []
    for npc in npcs:
        ident = "npc:%d" % npc["local_id"]
        at = cells.get(ident)
        if at is None or ident in keep or tuple(at) not in taken_seats or not person(npc):
            continue
        way = next((v for word, v in WAYS.items() if str(npc.get("movement", "")).endswith("FACE_" + word)), (0, 1))
        held = {tuple(c) for c in cells.values()}
        for dx, dz in ((-way[0], -way[1]), (-1, 0), (1, 0), (0, 1), (0, -1)):
            x, z = at[0] + dx, at[1] + dz
            if 0 <= z < len(grid) and 0 <= x < len(grid[z]) and grid[z][x] == "." and (x, z) not in held and (x, z) not in taken_seats:
                cells[ident] = (x, z)
                moved.append(ident)
                break
    return moved
