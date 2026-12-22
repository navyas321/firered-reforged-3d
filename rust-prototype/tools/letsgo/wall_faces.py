"""D-260, no invisible walls: a blocked cell shows what blocks it where one meets it.

FireRed's grid decides where one can walk (collision is never loosened to fit the picture). A blocked cell is an
invisible wall on a side when that side borders a cell one walks on and what is drawn covers under half of the side's
band (the half of the cell nearest that edge, 4 samples to a tile, the importer's own cover samples: any triangle
standing more than world_fit.HIGH above its ground, never tall grass or flowers). The cells with such a side are
listed per map in <map>_walls.json ({"cells": [[x, z], ...]}); the game reads the file and stands its own filler (the
kit's undergrowth, fence or signpost: src/world_fill.rs) on each, as on any blocked cell the models leave bare.

One function decides it, for the importer (which lists the cells before it fills them, so a Let's Go thing of the
area's own is drawn there, and lists what is left after) and for tools/world_gaps_report.py (which counts them).
"""
import glb_stage
import json
import math
import os

import world_fit

SUB = world_fit.SUB
FACE_BAND = 0.5    # how deep a side's band reaches into the blocked cell (tiles)
FACE_SHOWN = 0.5   # a side shows what blocks it when at least this much of its band is covered
OPEN_TILES = '.pgfL'   # the cells a side can border: ground, path, tall grass, flowers, a ledge (water and walls do not)


def walls_name(mid):
    return '%s_walls.json' % mid


def rect_samples(x0, z0, x1, z1):
    """The samples whose centres lie in the world rectangle (a cell spans x - 0.5 .. x + 0.5)."""
    out = set()
    for sx in range(math.floor((x0 + 0.5) * SUB), math.ceil((x1 + 0.5) * SUB)):
        for sz in range(math.floor((z0 + 0.5) * SUB), math.ceil((z1 + 0.5) * SUB)):
            cx, cz = (sx + 0.5) / SUB - 0.5, (sz + 0.5) / SUB - 0.5
            if x0 <= cx <= x1 and z0 <= cz <= z1:
                out.add((sx, sz))
    return out


def drawn_samples(node_tris, ground):
    """The samples covered by an area's triangles standing more than HIGH above the ground (`ground(x, z)`), as the
    importer's cover counts them. `node_tris`: [(node path, triangle)]."""
    samples = set()
    for path, tri in node_tris:
        if world_fit.walk_through(path):
            continue
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        if max(v[1] for v in tri) - ground(cx, cz) > world_fit.HIGH:
            samples |= world_fit.tri_samples(tri)
    return samples


def whole_cells(samples, cells):
    """`samples` and every sample of the given cells (a fence run, a sign, a building, a bridge rail stand over their cells)."""
    out = set(samples)
    for x, z in cells:
        out |= rect_samples(x - 0.5, z - 0.5, x + 0.5, z + 0.5)
    return out


# FireRed's warps whose way out is a blocked cell beside them (metatile_behaviors.h): an arrow warp's is the cell its arrow points to
# (world_fit.ARROW_WARPS), a cave door's (MB_CAVE_DOOR) the rock it is cut into.
MB_CAVE_DOOR = 0x60
ARROWS = {0x62: (1, 0), 0x63: (-1, 0), 0x64: (0, -1), 0x65: (0, 1)}


def way_out(fm, wx, wz, dx, dz):
    """Whether the side of a blocked cell met from cell (wx, wz), going (dx, dz), is a warp's way out (BUG-fba48c15): the opening the
    player leaves the map by, not a wall. A map without behaviours has none."""
    b = fm.get('behaviors')
    if not b:
        return False
    k = b[wz * len(fm['tiles'][0]) + wx]
    return k == MB_CAVE_DOOR or ARROWS.get(k) == (dx, dz)


def exit_cell(fm, x, z):
    """Whether blocked cell (x, z) is a warp's way out from a cell beside it (`way_out`): the exit's opening, which shows open."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    return any(0 <= x - dx < w and 0 <= z - dz < h and way_out(fm, x - dx, z - dz, dx, dz) for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0)))


def sides(fm, samples):
    """[(x, z, dx, dz, covered)] for every side of a blocked cell ('X') that borders a cell one walks on (OPEN_TILES): the
    share of that side's band under `samples`. A side that is a warp's way out (`way_out`: a cave's exit) is no wall and is not listed."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = []
    for z, row in enumerate(fm['tiles']):
        for x, ch in enumerate(row):
            if ch != 'X':
                continue
            for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0)):
                nx, nz = x + dx, z + dz
                if not (0 <= nx < w and 0 <= nz < h) or fm['tiles'][nz][nx] not in OPEN_TILES:
                    continue
                if way_out(fm, nx, nz, -dx, -dz):
                    continue
                x0, x1, z0, z1 = x - 0.5, x + 0.5, z - 0.5, z + 0.5
                if dx:
                    x0, x1 = (x1 - FACE_BAND, x1) if dx > 0 else (x0, x0 + FACE_BAND)
                else:
                    z0, z1 = (z1 - FACE_BAND, z1) if dz > 0 else (z0, z0 + FACE_BAND)
                band = rect_samples(x0, z0, x1, z1)
                out.append((x, z, dx, dz, len(band & samples) / max(len(band), 1)))
    return out


def bare_cells(fm, samples):
    """The blocked cells with a side under FACE_SHOWN: [(x, z)] sorted."""
    return sorted({(x, z) for x, z, _, _, c in sides(fm, samples) if c < FACE_SHOWN})


STAND_MARGIN = 0.1   # a piece "stands on" a cell when a sample lies inside the cell shrunk by this much on every side


def stood_on(samples, x, z):
    """Whether a piece of the model (a column, a wall, a fill piece: any triangle `drawn_samples` counts) stands on blocked cell (x, z)."""
    m = 0.5 - STAND_MARGIN
    return bool(rect_samples(x - m, z - m, x + m, z + m) & samples)


def bare_rock(fm, samples, cover, stood=None):
    """BUG-eb1fffef: the blocked cells of a cave the game would stand its own filler on (world_fill.rs fillers: a cell under half
    covered, `cover[z][x] < 0.5`, or one the walls file lists, a side met from a cell one walks on that shows nothing: `sides`),
    for the importer to draw the cave's own rock on. Never a way out (`exit_cell`: the cave's mouth stands there), a warp's cell
    or a sign's. Returns (cells, {cell: [(dx, dz) of its sides that show nothing]}, the cells of them under half covered)."""
    open_sides = {}
    for x, z, dx, dz, c in sides(fm, samples):
        if c < FACE_SHOWN:
            open_sides.setdefault((x, z), []).append((dx, dz))
    low = {(x, z) for z, row in enumerate(fm['tiles']) for x, ch in enumerate(row) if ch == 'X' and cover[z][x] < 0.5}
    keep_off = {tuple(w['at']) for w in fm.get('warps', [])} | {tuple(s['at']) for s in fm.get('signs', [])}
    cells = {c for c in set(open_sides) | low if c not in keep_off and not exit_cell(fm, *c)}
    # CAVE-WALL-1221 / VR-BOXES: a box only where nothing of the model stands on FireRed's rock cell. A column, a wall or a fill piece
    # on the cell IS what blocks it; a box beside it was the grey plate over Victory Road's drums. `stood` (a set) gets those cells.
    held = {c for c in cells if stood_on(samples, *c)}
    if stood is not None:
        stood |= held
    cells -= held
    return cells, {c: v for c, v in open_sides.items() if c in cells}, low & cells


def map_samples(out, entry, fm, ground, bridge_cover):
    """Everything an area draws, from the scenes the importer wrote (the area's models, its fills): the cover samples, and
    the cells a fence, a sign or a building shows whole."""
    by_scene = [(s, world_fit.glb_triangles(os.path.join(out, os.path.basename(s['path'])), materials=True)) for s in entry['scenes']]
    mats = [t for _, ts in by_scene for t in ts]
    node_tris = [(p, t) for p, _, t in mats]
    import scenery_kinds
    cells = world_fit.line_pieces(fm, node_tris, bool(entry.get('cave'))) | world_fit.building_cells(fm, world_fit.body_boxes(by_scene))
    # CE-3: a bridge's rails stand on cells FireRed blocks and cover them (the importer's cover says so too); CE-3b: so does its deck.
    cells |= set(bridge_cover(fm, [t for _, m_, t in mats if scenery_kinds.is_bridge(m_)], ground,
                              decks=[t for _, m_, t in mats if scenery_kinds.is_bridge_deck(m_)]))
    # BUG-39d0632d (Three Isle Port): a cell the gate drawn at a way in stands on is no invisible wall: listed, the game stood a stone on it, out of the gate
    cells |= world_fit.mouth_door_cells(fm, by_scene)
    return whole_cells(drawn_samples(node_tris, ground), cells)


def write_walls(out, mid, entry, fm, ground, bridge_cover):
    """Writes <mid>_walls.json: the blocked cells of this map that still show no cover on a side one meets them from."""
    samples = map_samples(out, entry, fm, ground, bridge_cover)
    cells = bare_cells(fm, samples)
    if entry.get('cave'):      # BUG-d497c68c: the game's filler in a cave is a leafy bush: never beside a stone that already stands on the cell
        cells = [c for c in cells if not stood_on(samples, *c)]
    glb_stage.put(os.path.join(out, walls_name(mid)), json.dumps({'cells': [list(c) for c in cells]}).encode())      # whole, then put in place: a holder is waited out
    return cells
