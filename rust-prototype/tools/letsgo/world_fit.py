"""Fitting a Let's Go area model to FireRed's map, by rule, for any map (BL-3101, BL-3103, BL-3104; design
WORLD-reads-as-it-plays WR-7, WR-10). Pure Python (no numpy), shared by the field importer and the world gaps report.

- doors(): the drawn doors of an area model: the parts of its `inndoor` node, each a box open on one side.
- fit_moves(): where each building and each sign of the area goes so that its door stands on FireRed's entry
  tile (the face the player walks through) and each sign on FireRed's sign cell. Returns a function that gives
  every connected part of the model its move; the importer applies it (gf2glb.convert(shift=...)).
- shared_edge(): the cells two connected maps share along their edge, and which of them are open in both.
- cover(): how much of each cell is covered by drawn triangles standing more than a quarter of a tile high.

Positions are FireRed tiles unless named model units (100 per tile). An area model's root is (tx, tz, scale).
"""
import step_clock
import contextlib
import json
import math
import os
import struct
import glb_stage
import threading
import time

import numpy as np

import scenery_kinds

# What a material is (building, sign, ...) comes from the one table of letsgo_kinds.json (SF-7).
SIGN_MATS = ('signboard',)
# Parts of a building that are a sign in FireRed's sense (a mailbox beside a house is a FireRed sign cell).
SIGN_NODES = ('_post',)
HIGH = 0.25
SUB = 4
# Things one walks through in both games (tall grass, flowers): they never show a cell blocked nor make an open
# one look blocked (the kit's own grass pieces on FireRed's grass cells are not counted either).
WALK_THROUGH = ('_grass', 'grass_s', 'flower')
# WR-4 is about what stands in the way: a part wholly above this (tiles over the ground: higher than RED and every
# door's top) hangs overhead, as a lab's emblem over its door, and does not make the cell under it look blocked.
# OVERHEAD is CLEARANCE (below, after HEAD): the one height the placement check and the gap report both use (D-617).


def walk_through(path):
    p = path.lower()
    return any(k in p for k in WALK_THROUGH)

# Doors the rule cannot find, by map and entry tile: (door centre x, z, opening) in tiles, written by hand. Every
# row needs a comment saying why the rule could not find it. Empty: every door of the imported areas is found.
DOOR_CORRECTIONS = {}


def bone_path(m, i):
    bones, names, seen = m['bones'], [], set()
    while 0 <= i < len(bones) and i not in seen:
        seen.add(i)
        names.append(bones[i]['name'] or '')
        i = bones[i]['parent']
    return '/'.join(reversed(names))


def _components(n, polys):
    """The connected components of the n vertices joined by the triangles of `polys` (flat index lists, a trailing partial triple ignored): each a list of
    its vertices in order, the lists in order of their lowest vertex. A union-find with its `find` written out in the loop (a call for each of a triangle's
    three corners was most of the time: 83 million of them in one import) and a triangle whose corners already share a root passed over."""
    parent = list(range(n))
    for f in polys:
        m = len(f) // 3 * 3
        for x, y, z in zip(f[0:m:3], f[1:m:3], f[2:m:3]):
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            while parent[y] != y:
                parent[y] = parent[parent[y]]
                y = parent[y]
            if y != x:
                parent[y] = x
            while parent[z] != z:
                parent[z] = parent[parent[z]]
                z = parent[z]
            if z != x:
                parent[z] = x
    out = {}
    for v in range(n):
        r = v
        while parent[r] != r:
            parent[r] = parent[parent[r]]
            r = parent[r]
        out.setdefault(r, []).append(v)
    return sorted(out.values(), key=min)


class Placed:
    """A model's vertices placed at `root` (tx, tz, scale): each mesh's [(x, y, z) tiles], made once from its positions alone
    (`decode_positions(mesh)` -> (n, positions), gf2glb.decode_positions) and shared by parts() and area_rules.model_parts(), which
    otherwise each make their own from a decode of every attribute. The lists are never changed by their users."""

    def __init__(self, m, root, decode_positions):
        self.m, self.root, self.decode_positions, self.meshes = m, root, decode_positions, {}

    def __call__(self, mi):
        """(n, the placed vertices) of mesh `mi`."""
        if mi not in self.meshes:
            tx, tz, s = self.root
            n, ps = self.decode_positions(self.m['meshes'][mi])
            self.meshes[mi] = (n, [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in ps])
        return self.meshes[mi]


def parts(m, root, decode, placed=None):
    """Every connected part of the model: dict(group, first (its lowest vertex), path, mats, verts [(x, y, z) tiles],
    centre (x, z)). Parts are named (group, first) as gf2glb.convert(shift=...) names them. `placed`: a Placed of the model at
    `root`, whose vertices are used (and shared) instead of decoding each mesh here."""
    tx, tz, s = root
    out = []
    for gi, grp in enumerate(m['groups']):
        mesh = m['meshes'][grp['mesh']]
        if placed is not None:
            n, pos = placed(grp['mesh'])
        else:
            n, cols = decode(mesh)
            pos = [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]]
        mats = sorted({m['materials'][p['material']]['name'] or '' for p in mesh['polys']})
        path = bone_path(m, grp['bone'])
        for comp in _components(n, [p['faces'] for p in mesh['polys']]):
            vs = [pos[v] for v in comp]
            out.append(dict(group=gi, first=min(comp), path=path, mats=mats, verts=vs,
                            centre=(sum(v[0] for v in vs) / len(vs), sum(v[2] for v in vs) / len(vs))))
    return out


def _bbox(vs):
    return (min(v[0] for v in vs), max(v[0] for v in vs), min(v[2] for v in vs), max(v[2] for v in vs))


def is_door(p):
    """A part under a node that marks a doorway, gate or cave mouth (letsgo_kinds.json door_nodes, SF-4)."""
    return scenery_kinds.is_door_node(p['path'])


def doors(all_parts):
    """The drawn doors: the parts under a door node (SF-4: `inndoor`, `doorway`, `door_frame`, a gate's entrance, a
    cave mouth), grouped into boxes per node (the quads of one door lie within a tile of each other). Each door:
    centre (x, z), its box, the side it opens to ('down' = +z, south, FireRed's direction names), found as the one
    side of the box with no wall, its node and its kind (house, pc, shop, gym, museum, gate, cave)."""
    quads = [p for p in all_parts if is_door(p)]
    boxes = []
    for q in quads:
        b = _bbox(q['verts'])
        node = scenery_kinds.door_node(q['path'])
        for box in boxes:
            bb = box['bbox']
            if box['node'] == node and b[0] <= bb[1] + 0.3 and b[1] >= bb[0] - 0.3 and b[2] <= bb[3] + 0.3 and b[3] >= bb[2] - 0.3:
                box['quads'].append(b)
                box['parts'].append((q.get('group'), q.get('first')))
                box['bbox'] = (min(bb[0], b[0]), max(bb[1], b[1]), min(bb[2], b[2]), max(bb[3], b[3]))
                break
        else:
            boxes.append(dict(bbox=b, quads=[b], node=node, parts=[(q.get('group'), q.get('first'))]))
    out = []
    for box in boxes:
        x0, x1, z0, z1 = box['bbox']
        flat = 0.02
        sides = {'left': any(abs(q[1] - q[0]) < flat and abs(q[0] - x0) < flat for q in box['quads']),
                 'right': any(abs(q[1] - q[0]) < flat and abs(q[0] - x1) < flat for q in box['quads']),
                 'up': any(abs(q[3] - q[2]) < flat and abs(q[2] - z0) < flat for q in box['quads']),
                 'down': any(abs(q[3] - q[2]) < flat and abs(q[2] - z1) < flat for q in box['quads'])}
        missing = [k for k, v in sides.items() if not v]
        opening = missing[0] if len(missing) == 1 else 'down'
        out.append(dict(centre=((x0 + x1) / 2, (z0 + z1) / 2), bbox=box['bbox'], opening=opening, found=len(missing) == 1,
                        node=box['node'], kind=scenery_kinds.door_kind(box['node']), parts=box['parts']))
    return out


def door_face(door):
    """Where a door's opening is: (x, z) of the middle of its open side."""
    x0, x1, z0, z1 = door['bbox']
    cx, cz = door['centre']
    return {'down': (cx, z1), 'up': (cx, z0), 'left': (x0, cz), 'right': (x1, cz)}[door['opening']]


def tile_face(tile, opening):
    """The face of an entry tile the player walks through for a door opening to that side."""
    x, z = tile
    return {'down': (x, z + 0.5), 'up': (x, z - 0.5), 'left': (x - 0.5, z), 'right': (x + 0.5, z)}[opening]


# FireRed's arrow warps (pokefirered include/constants/metatile_behaviors.h:74-77): MB_EAST_ARROW_WARP 0x62, MB_WEST_ARROW_WARP 0x63,
# MB_NORTH_ARROW_WARP 0x64, MB_SOUTH_ARROW_WARP 0x65, by the side of the cell the arrow points to.
ARROW_WARPS = {0x62: 'right', 0x63: 'left', 0x64: 'up', 0x65: 'down'}


def entry_face(entry, opening):
    """The face a building's door is set on for an entry (`entries`). A door cell (a house's MB_WARP_DOOR, a cave door) is in the building's
    front: the face is the cell's side the door opens to (`tile_face`). An arrow warp is not: the player stands ON the warp cell and is
    warped when he walks on the way its arrow points (field_control_avatar.c:825-840 TryArrowWarp, :944-958 IsArrowWarpMetatileBehavior),
    so the cell is ground in front of the building and the building's face is the cell's side the arrow points to (Saffron's Route 8 gate:
    (58, 27) is MB_EAST_ARROW_WARP, its gate's west face at x 58.5, not 57.5 over the cell one walks up by)."""
    side = entry.get('arrow')
    return tile_face(entry['at'], side if side else opening)


# FireRed's LAYOUT_ISLAND_HARBOR (the ferry room every Sevii island, Navel Rock and Birth Island board from) is the one layout wearing this secondary tileset.
ISLAND_HARBOR_TILESET = 'secondary/island_harbor'


def is_gangway(to):
    """A warp into a ferry harbour (the map dict `to`, by FireRed's own tileset of LAYOUT_ISLAND_HARBOR, not by its name) is the end of the island's pier,
    entered by a south arrow warp: no door of a building, so no entry and no building stands on it (a Route 25 house stood on Birth Island's pier,
    its walls over cells the island's rock then lost)."""
    return ISLAND_HARBOR_TILESET in to['tilesets']


def entries(fm, maps, ports=False):
    """FireRed's ways in on this map (SF-4): the warps into a building (an indoor map), and on a map joined to others
    by connections the warps into a map joined to none (a cave mouth). Warp cells side by side into the same map
    are one entry (a gate's two cells). Each: dict(at (x, z), cells, map, kind).
    `ports` (BUG-2cf6cddb, Q4): a Sevii island's pier ends in an arrow warp into the ferry harbour; FireRed draws a port there (the block of metatiles the warp opens into),
    which the island has as a Let's Go building by the rule of its houses: with `ports` that warp is an entry of kind 'house' like a door's, facing the arrow's side."""
    out = []
    behaviours = fm.get('behaviors') or []
    width = len(fm['tiles'][0])
    for w in fm['warps']:
        to = maps.get(w['map'], {})
        port = ports and is_gangway(to) and (behaviours[w['at'][1] * width + w['at'][0]] if behaviours else None) in ARROW_WARPS
        if is_gangway(to) and not port:
            continue
        # V10 (BUG-ba8e76dc): FireRed's cave door (MB_CAVE_DOOR) under the sky is a mouth, also on an island's map no other map joins
        door = _under_sky(fm) and behaviours and behaviours[w['at'][1] * width + w['at'][0]] == MB_CAVE_DOOR and to.get('map_type') == 'MAP_TYPE_UNDERGROUND'
        if not (port or door or to.get('indoor') or (fm['connections'] and to and not to.get('connections') and w['map'] != fm['id'])):
            continue
        x, z = w['at']
        e = next((e for e in out if e['map'] == w['map'] and any(abs(x - a) + abs(z - b) == 1 for a, b in e['cells'])), None)
        if e is None:
            out.append(dict(cells=[(x, z)], map=w['map']))
        else:
            e['cells'].append((x, z))
    for e in out:
        e['at'] = (sum(c[0] for c in e['cells']) / len(e['cells']), sum(c[1] for c in e['cells']) / len(e['cells']))
        e['kind'] = scenery_kinds.door_kind(e['map']) or ('house' if maps.get(e['map'], {}).get('indoor') or is_gangway(maps.get(e['map'], {'tilesets': []})) else 'cave')
        # An entry of arrow warps (every cell the same arrow): the side its arrow points to (`entry_face`); None for any other way in.
        arrows = {ARROW_WARPS.get(behaviours[z * width + x]) if behaviours else None for x, z in e['cells']}
        e['arrow'] = arrows.pop() if len(arrows) == 1 else None
    # WAY-KIND (BUG-26a22704, BUG-1664c46c): an arrow warp into another map under the sky is open ground (stone steps, or a gap between trees or rocks, which
    # FireRed's own cells draw): no mouth and no building. A way into a cave or a room keeps its own.
    return [e for e in out if not (e['arrow'] and _under_sky(maps.get(e['map'], {})))]


def _under_sky(fm):
    return fm.get('map_type') in ('MAP_TYPE_TOWN', 'MAP_TYPE_CITY', 'MAP_TYPE_ROUTE', 'MAP_TYPE_OCEAN_ROUTE')


MB_CAVE_DOOR = 0x60

# pokefirered include/constants/metatile_behaviors.h:74-77: the arrow warps, each with the step that takes one through it.
ARROW_WARP_STEP = {0x62: (1, 0), 0x63: (-1, 0), 0x64: (0, -1), 0x65: (0, 1)}


def cave_exits(fm, maps, cave_maps):
    """stills10-diglett-entrances-sealed: a cave's ways out FireRed draws in its own wall: each warp on an arrow-warp cell (MB_*_ARROW_WARP) to a
    map that is no floor of a cave (`cave_maps`, nor one FireRed calls underground). Each is an entry of kind 'cave' whose cell is the wall cell
    the arrow walks one into (FireRed's exit tiles: the Diglett's Cave entrances' (4, 7)), so the cave mouth stands in that wall and opens onto
    the warp cell. Each: dict(at, cells, map, kind, warp)."""
    w = len(fm['tiles'][0])
    out = []
    for wp in fm['warps']:
        x, z = wp['at']
        step = ARROW_WARP_STEP.get(fm['behaviors'][z * w + x])
        to = maps.get(wp['map'], {})
        if step is None or wp['map'] in cave_maps or to.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        cell = (x + step[0], z + step[1])
        out.append(dict(at=cell, cells=[cell], map=wp['map'], kind='cave', warp=(x, z)))
    return out


def entry_tiles(fm, maps):
    """Where FireRed's entries are (the middle of each entry's cells)."""
    return [e['at'] for e in entries(fm, maps)]


def door_pairs(placed, entry_list, limit):
    """Each door paired with an entry (nearest first, one to one, within `limit`): the move (dx, dz) that brings the
    door's opening onto the entry's face."""
    tiles = [e['at'] for e in entry_list]
    pairs = _match([d['centre'] for d in placed], tiles, limit)
    out = []
    for i, j in pairs.items():
        fx, fz = door_face(placed[i])
        tx, tz = tile_face(tiles[j], placed[i]['opening'])
        out.append((tx - fx, tz - fz))
    return out


def _match(things, targets, limit, ok=None):
    """Pairs each thing (x, z) with a target (x, z), nearest first, one to one, within `limit` tiles (`ok(i, j)`: may thing i take target j)."""
    pairs = sorted(((math.hypot(a[0] - b[0], a[1] - b[1]), i, j) for i, a in enumerate(things) for j, b in enumerate(targets)))
    used_i, used_j, out = set(), set(), {}
    for d, i, j in pairs:
        if d <= limit and i not in used_i and j not in used_j and (ok is None or ok(i, j)):
            out[i] = j
            used_i.add(i)
            used_j.add(j)
    return out


def is_building(p):
    return bool(p['mats']) and all(scenery_kinds.kind(n) == 'building' for n in p['mats'])


def is_sign(p, cave=False):
    """A sign's part: by its material or its node. In a cave (MC-4) every part under a signboard node, whatever its material
    (the glass is a `bldg_*` one); outdoors the rule stays as the released maps have it (MC-8)."""
    if p['mats'] and all(scenery_kinds.is_building_sign(n) for n in p['mats']):
        return False        # CE-6: a building's own big sign (the Bike Shop's) moves with its building
    return (any(k in n for n in p['mats'] for k in SIGN_MATS) or any(k in seg for seg in p['path'].split('/') for k in SIGN_NODES)
            or (cave and scenery_kinds.is_sign_node(p['path'])))


def sign_cells(fm, cave=False):
    """FireRed's sign cells: its sign props and its `signs` (bg events: outdoors too, where props name the signs of Pallet and Route 1 alone; OWN-SIGN)."""
    cells = [tuple(p['at']) for p in fm.get('props', []) if p.get('kind') == 'sign']
    cells += [tuple(s['at']) for s in fm.get('signs', []) if s.get('at') and tuple(s['at']) not in cells]
    return cells


def spare_takes(door, tile):
    """Whether a door that is no drawn doorway (fit_moves `spare`) may take an entry tile: the box of the building round it
    (`building_box`, import_letsgo_field.instance_doors) holds or touches the entry's cell, and the entry lies ahead of the door, across
    its opening, at most a cell to its side. A frameless door is a weaker sign than a drawn doorway (the model's house nodes hold several
    houses: Saffron's area07_minka is one row of houses 24 cells long), so it never pairs an entry beside or away from its building: on
    0.20.5's files this keeps Saffron's Dojo, Fan Club and Silph Co. and Vermilion's four houses, and leaves out a row of houses 4.3 cells
    beside Saffron's (27, 21), two houses whose box ends two and seven cells short of (22, 14) and (43, 38), and Route 10's Power Plant door
    3.5 cells beside (2, 37), whose building is already drawn for (7, 40) and shared with it (SF-4c)."""
    b = door.get('building_box')
    if b is None:
        return False
    x, z = tile
    holds = b[0] - 0.5 <= x <= b[1] + 0.5 and b[2] - 0.5 <= z <= b[3] + 0.5
    side = abs(x - door['centre'][0]) if door['opening'] in ('down', 'up') else abs(z - door['centre'][1])
    return holds and side <= 1.0


OWN_FRONT_HEIGHT = 1.5      # OB-3 (c): the front of a building's walls is read on what stands within this over its lowest point
OWN_FRONT_BAND = 0.6        # ... and within this of the side that faces the entry's way out
OWN_DOOR_WIDTH = 1.0        # the door set on the front's middle: one cell wide
OWN_MAX_SIDE = 12.0         # OB-2: a box with a side over this is a town's worth of houses touching, no building (Saffron's 41 x 48): no entry takes it
OWN_MIN_AREA = 6.0          # OB-2: a box under this many cells (Saffron's 1 x 0.9 prop at (22, 11)) is no building to live in
OWN_SKIP_KINDS = ()         # (the first change skipped every gate's entry; a gate's entry now takes the map's own gate house only: OWN_GATE_NODES)
OWN_GATE_NODES = ('iriguti', 'gate')      # OB-2: a building whose node name holds one of these is a gate house of the map's own model; a gate's entry takes no other building
OWN_ROW_SIDE = 30.0         # OB-2: a row of houses (a cluster of parts of one of the model's big groups) longer than OWN_MAX_SIDE is a building up to this long (Saffron's 24)
OWN_ROW_ID = 100000         # (the id a row of houses is given beside the model's group numbers)


def way_side(fm, entry):
    """OB-3 (c): the side of a building that faces an entry's way out ('up', 'down', 'left', 'right'): an arrow warp's cell says it (one walks in the way the
    arrow points, so the way out is the other side), else the side most of the cells beside the entry's cells one walks on are on; None when no side has more."""
    if entry.get('arrow'):
        return OPPOSITE[entry['arrow']]
    cells = {tuple(c) for c in entry['cells']}
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    count = {}
    for x, z in cells:
        for side, (dx, dz) in (('up', (0, -1)), ('down', (0, 1)), ('left', (-1, 0)), ('right', (1, 0))):
            nx, nz = x + dx, z + dz
            if (nx, nz) not in cells and 0 <= nx < w and 0 <= nz < h and fm['tiles'][nz][nx] not in 'XW':
                count[side] = count.get(side, 0) + 1
    top = max(count.values()) if count else 0
    best = [s for s, n in count.items() if n == top]
    return best[0] if len(best) == 1 else None


def refuses(entry_kind, door_kind):
    """#11 (G25), OB-4 (i): a hut's entry never takes a gate's door, and a hut's own door (`gate02_entrance`, `bldg_gate02`: the Underground Path's) takes only a hut's entry."""
    return (entry_kind == 'hut' and door_kind == 'gate') or (door_kind == 'hut' and entry_kind != 'hut')


def box_gap(tile, box):
    """The distance from an entry's cell to a box (x0, x1, z0, z1): 0 inside it."""
    x, z = tile
    return math.hypot(max(box[0] - x, 0.0, x - box[1]), max(box[2] - z, 0.0, z - box[3]))


def part_clusters(parts, gap=0.25):
    """OB-2: parts whose boxes lie within `gap` of each other are one cluster (a house, or a row of houses side by side): [[part]]."""
    boxes = [_bbox(p['verts']) for p in parts]
    parent = list(range(len(parts)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i
    order = sorted(range(len(parts)), key=lambda i: boxes[i][0])
    active = []      # the boxes whose right edge still reaches the next one's left (sweep along x)
    for i in order:
        bi = boxes[i]
        active = [k for k in active if boxes[k][1] + gap >= bi[0]]
        for k in active:
            bk = boxes[k]
            if bk[2] - gap <= bi[3] and bi[2] - gap <= bk[3]:
                parent[find(i)] = find(k)
        active.append(i)
    out = {}
    for i in range(len(parts)):
        out.setdefault(find(i), []).append(parts[i])
    return list(out.values())


def is_gate_house(parts):
    """OB-2: parts of a gate house of the model (a node named `iriguti`, or holding `gate`)."""
    return any(w in seg.lower() for p in parts for seg in (p['path'] or '').split('/')[1:2] for w in OWN_GATE_NODES)


def front_door(verts, side):
    """OB-3 (c): a door on the middle of the front of a building's walls. `verts`: the building's vertices (x, y, z); `side`: the side that faces the way out.
    Of the vertices within OWN_FRONT_HEIGHT over the lowest, those within OWN_FRONT_BAND of that side: the middle of their extent along it. A door
    dict as `doors()` makes them (found False, no parts of its own)."""
    foot = min(v[1] for v in verts)
    low = foot + OWN_FRONT_HEIGHT
    walls = [v for v in verts if v[1] <= low]
    ax = 0 if side in ('up', 'down') else 2      # the axis the side runs along
    at = {'down': max(v[2] for v in walls), 'up': min(v[2] for v in walls), 'right': max(v[0] for v in walls), 'left': min(v[0] for v in walls)}[side]
    key = 2 if side in ('up', 'down') else 0
    front = [v for v in walls if abs(v[key] - at) <= OWN_FRONT_BAND] or walls
    lo, hi = min(v[ax] for v in front), max(v[ax] for v in front)
    mid = (lo + hi) / 2
    hw = OWN_DOOR_WIDTH / 2
    if side == 'down':
        box = (mid - hw, mid + hw, at - 0.1, at)
    elif side == 'up':
        box = (mid - hw, mid + hw, at, at + 0.1)
    elif side == 'right':
        box = (at - 0.1, at, mid - hw, mid + hw)
    else:
        box = (at, at + 0.1, mid - hw, mid + hw)
    return dict(centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2), bbox=box, opening=side, found=False, foot=foot)


MADE_FRONT = 'own_building:'      # the node name of a door that is no doorway of the model: the middle of a building's front wall (own_building_pairs); a row of houses gets its town's house door on it


def own_building_pairs(found, pairs, tiles, kinds, entry_rows, fm, all_parts, limit, cave, log, map_id, bars=None):
    """OB-2 (OWN-BUILDINGS-1221): after the doors are paired as they are, each entry still unmatched takes the nearest building of the map's own model that
    no door holds, by the gap between the entry's cell and the building's box, nearest first, one to one, within `limit`. A building is the building
    parts that touch (a quarter tile) of the groups no paired door holds. Its door, in this order (OB-3): (a) a drawn door of the model no entry took,
    however far, that stands in its box; (c) the middle of the front of its walls, on the side that faces the entry's way out. `pairs` and `found` get
    the new pairs; returns the buildings taken: [(entry index, door index, [group])]."""
    groups = {}
    gparts = {}
    for p in all_parts:
        if is_building(p) and not is_door(p) and not is_sign(p, cave):
            groups.setdefault(p['group'], []).extend(p['verts'])
            gparts.setdefault(p['group'], []).append(p)
    paired = [found[i]['centre'] for i in pairs]
    free = {}
    for gi, vs in groups.items():
        x0, x1, z0, z1 = _bbox(vs)
        held = [c for c in paired if x0 - 0.6 <= c[0] <= x1 + 0.6 and z0 - 0.6 <= c[1] <= z1 + 0.6]
        if not held:
            free[gi] = vs
    if not free:
        return []
    # the buildings: groups whose boxes touch are one
    ids = sorted(free)
    parent = {g: g for g in ids}

    def find(g):
        while parent[g] != g:
            parent[g] = parent[parent[g]]
            g = parent[g]
        return g
    box = {g: _bbox(free[g]) for g in ids}
    for i, a in enumerate(ids):
        for b in ids[i + 1:]:
            ba, bb = box[a], box[b]
            if ba[0] - 0.25 <= bb[1] and bb[0] - 0.25 <= ba[1] and ba[2] - 0.25 <= bb[3] and bb[2] - 0.25 <= ba[3]:
                parent[find(b)] = find(a)
    buildings = {}
    for g in ids:
        buildings.setdefault(find(g), []).append(g)
    boxes = {r: _bbox([v for g in gs for v in free[g]]) for r, gs in buildings.items()}
    for r in [r for r, b in boxes.items() if b[1] - b[0] > OWN_MAX_SIDE or b[3] - b[2] > OWN_MAX_SIDE or (b[1] - b[0]) * (b[3] - b[2]) < OWN_MIN_AREA]:
        del buildings[r], boxes[r]
    bverts = {r: [v for g in gs for v in free[g]] for r, gs in buildings.items()}
    bparts = {r: [p for g in gs for p in gparts[g]] for r, gs in buildings.items()}
    # Houses side by side in one big group (Saffron's `area07_minka`: every house of the town is three groups): the groups are no building, their clusters
    # of parts are. A cluster that holds a door an entry took is that entry's; a row up to OWN_ROW_SIDE long is one building.
    rows = []
    for gi, vs in groups.items():
        b = _bbox(vs)
        if b[1] - b[0] > OWN_MAX_SIDE or b[3] - b[2] > OWN_MAX_SIDE:
            rows.extend(gparts[gi])
    for n, cl in enumerate(part_clusters(rows) if rows else []):
        vs = [v for p in cl for v in p['verts']]
        b = _bbox(vs)
        if b[1] - b[0] > OWN_ROW_SIDE or b[3] - b[2] > OWN_ROW_SIDE or (b[1] - b[0]) * (b[3] - b[2]) < OWN_MIN_AREA:
            continue
        if any(b[0] - 0.6 <= c[0] <= b[1] + 0.6 and b[2] - 0.6 <= c[1] <= b[3] + 0.6 for c in paired):
            continue
        r = OWN_ROW_ID + n
        buildings[r], boxes[r], bverts[r], bparts[r] = [], b, vs, cl
    open_tiles = [j for j in range(len(tiles)) if j not in pairs.values() and kinds[j] not in OWN_SKIP_KINDS]
    if not open_tiles or not buildings:
        return []
    cand = sorted((box_gap(tiles[j], boxes[r]), j, r) for j in open_tiles for r in buildings)
    taken_t, taken_b, out = set(), set(), []
    for gap, j, r in cand:
        if gap > limit or j in taken_t or r in taken_b:
            continue
        if kinds[j] == 'gate' and not is_gate_house(bparts[r]):
            continue      # (a gate's entry takes the map's own gate house or none: another route's gate is a stand-in)
        x0, x1, z0, z1 = boxes[r]
        if bars and any(x0 - 1.0 <= d['centre'][0] <= x1 + 1.0 and z0 - 1.0 <= d['centre'][1] <= z1 + 1.0 and bars(d, entry_rows[j]) for d in found):
            continue      # (landmark-own-kind: a house's entry takes no landmark's building)
        # (a) a drawn door no entry took, standing in the building's box (however far from the entry)
        own = [i for i, d in enumerate(found) if i not in pairs and x0 - 1.0 <= d['centre'][0] <= x1 + 1.0 and z0 - 1.0 <= d['centre'][1] <= z1 + 1.0
               and not refuses(kinds[j], d.get('kind'))]
        if own:
            i = min(own, key=lambda i: math.hypot(found[i]['centre'][0] - tiles[j][0], found[i]['centre'][1] - tiles[j][1]))
            door_i, how = i, 'its own door ' + str(found[i].get('node'))
        else:
            if kinds[j] == 'hut' or any(i not in pairs and x0 - 1.0 <= d['centre'][0] <= x1 + 1.0 and z0 - 1.0 <= d['centre'][1] <= z1 + 1.0 for i, d in enumerate(found)):
                continue      # (a hut entry has its own door's building only; a building whose own door the kind refuses is another kind's)
            side = way_side(fm, entry_rows[j])
            if side is None:
                cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
                dx, dz = tiles[j][0] - cx, tiles[j][1] - cz
                inside = x0 <= tiles[j][0] <= x1 and z0 <= tiles[j][1] <= z1
                side = 'down' if inside else (('right' if dx > 0 else 'left') if abs(dx) > abs(dz) else ('down' if dz > 0 else 'up'))
            d = front_door(bverts[r], side)
            d.update(node=MADE_FRONT + (','.join(str(g) for g in sorted(buildings[r])) or 'row:%d' % (r - OWN_ROW_ID)), kind=kinds[j],
                     parts=[(p['group'], p['first']) for p in (all_parts if buildings[r] else bparts[r]) if p['group'] in buildings[r] and is_building(p)] if buildings[r]
                     else [(p['group'], p['first']) for p in bparts[r]])
            found.append(d)
            door_i, how = len(found) - 1, 'the middle of the front of its walls (%s)' % side
        found[door_i] = dict(found[door_i], ob2=True, own_groups=sorted(buildings[r]))      # (OB-5: place_building asks more of a building an entry took by this rule; own_groups: the groups it is)
        pairs[door_i] = j
        taken_t.add(j)
        taken_b.add(r)
        out.append((j, door_i, sorted(buildings[r])))
        log(f"{map_id}: entry tile {tiles[j]} ({kinds[j]}) takes the nearest building no door holds (OB-2): groups {sorted(buildings[r])} at x {x0:.1f}..{x1:.1f} z {z0:.1f}..{z1:.1f}, "
            f"{gap:.1f} cells away, door: {how}")
    return out



def fit_moves(all_parts, fm, maps, map_id='', log=print, entry_list=None, limit=3.0, cave=False, spare=(), own_buildings=False, bars=None):
    """The rule (WR-10): each drawn door is paired with FireRed's nearest entry tile, and its building (every building
    part whose group's box holds that door and no other) moves so the door's opening lies on the entry tile's face.
    Each sign (a signboard, or a mailbox part of a building) moves onto FireRed's nearest sign cell. Returns
    (shift(part) -> (dx, dz) in tiles, report dict). entry_list: the entries to pair with (default: all the map's).
    The report also names the parts (group, lowest vertex) that are not drawn (SF-4: a building, door or sign where
    FireRed has none: "gone_parts") and those placed on an entry ("placed_parts").
    `spare`: doors that are no drawn doorway (import_letsgo_field.instance_doors: the zone's door instances no doorway frame holds). They pair,
    within the same `limit`, only with the entries no drawn door pairs (BUG-268a6413: Saffron's Fighting Dojo has no doorway node; Let's Go
    sets its door, town011_door03, from the zone's placement). A spare door no entry takes is no unmatched door."""
    found = doors(all_parts)
    entry_rows = entries(fm, maps) if entry_list is None else entry_list
    tiles = [e['at'] for e in entry_rows]
    kinds = [e.get('kind') for e in entry_rows]
    fixed = DOOR_CORRECTIONS.get(map_id, {})
    for t, (x, z, opening) in fixed.items():
        found = [d for d in found if math.hypot(d['centre'][0] - x, d['centre'][1] - z) > 0.5]
        found.append(dict(centre=(x, z), bbox=(x - 0.5, x + 0.5, z - 0.5, z + 0.5), opening=opening, found=False, tile=t))
    # #11 (G25): the Underground Path's hut is no gatehouse: a drawn gate's door is never paired with a hut's entry (Route 5's gate was drawn on the
    # hut and again, as a stand-in, on the Saffron gate: one building twice).
    pairs = _match([d['centre'] for d in found], tiles, limit, ok=lambda i, j: not refuses(kinds[j], found[i].get('kind')) and not (bars and bars(found[i], entry_rows[j])))
    drawn_n = len(found)      # found[drawn_n:]: the spare doors paired below
    if spare:
        free = [j for j in range(len(tiles)) if j not in pairs.values()]
        taken = _match([d['centre'] for d in spare], [tiles[j] for j in free], limit,
                       ok=lambda i, j: not refuses(kinds[free[j]], spare[i].get('kind')) and spare_takes(spare[i], tiles[free[j]])
                       and not (bars and bars(spare[i], entry_rows[free[j]])))
        found = list(found)
        for i, j in sorted(taken.items()):
            pairs[len(found)] = free[j]
            found.append(spare[i])
            log(f"{map_id}: entry tile {tiles[free[j]]} takes the door Let's Go sets with no doorway of its own ({spare[i]['node']} at "
                f"{spare[i]['centre'][0]:.2f},{spare[i]['centre'][1]:.2f}): its building is the one round it")
    own_taken = own_building_pairs(found, pairs, tiles, kinds, entry_rows, fm, all_parts, limit, cave, log, map_id, bars) if own_buildings else []
    moves = []  # (door index, dx, dz)
    report = dict(doors=[], unmatched_doors=[], unmatched_tiles=[], buildings_without_door=[], signs=[], unmatched_signs=[],
                  gone_parts=[], placed_parts=[], unmatched_door_list=[], paired=[], own_buildings=[], gone_buildings=[])
    for i, d in enumerate(found):
        if i not in pairs:
            report['unmatched_doors'].append([round(c, 2) for c in d['centre']])
            report['unmatched_door_list'].append(d)
            report['gone_parts'].extend(d.get('parts', []))
            log(f'{map_id}: drawn door at {d["centre"][0]:.2f},{d["centre"][1]:.2f} has no FireRed entry tile within {limit} tiles')
            continue
        tile = tiles[pairs[i]]
        fx, fz = door_face(d)
        tx, tz = entry_face(entry_rows[pairs[i]], d['opening'])
        moves.append((i, tx - fx, tz - fz))
        report['doors'].append(dict(tile=list(tile), opening=d['opening'], move=[round(tx - fx, 3), round(tz - fz, 3)]))
        report['paired'].append((d, tile))
    report['own_buildings'] = [dict(tile=list(tiles[j]), groups=gs, door=found[i].get('node'), at=[round(c, 2) for c in found[i]['centre']]) for j, i, gs in own_taken]
    for j, t in enumerate(tiles):
        if j not in pairs.values():
            report['unmatched_tiles'].append(list(t))
            log(f'{map_id}: entry tile {t} has no drawn door within {limit:g} tiles: its building is left where the model has it')
    # Each building group's box (all its parts), and the doors in it.
    groups = {}
    for p in all_parts:
        if is_building(p) and not is_door(p) and not is_sign(p, cave):
            g = groups.setdefault(p['group'], [])
            g.extend(p['verts'])
    # setup-speed: each group's box once. A group can be every house of a town, and the two loops below asked its box four times for each building that stays
    # (Celadon's pairing: 290 of 384 s).
    gbox = {g: _bbox(vs) for g, vs in groups.items()}
    owner = {}
    for gi in groups:
        x0, x1, z0, z1 = gbox[gi]
        inside = [k for k, (i, _, _) in enumerate(moves)
                  if x0 - 0.6 <= found[i]['centre'][0] <= x1 + 0.6 and z0 - 0.6 <= found[i]['centre'][1] <= z1 + 0.6
                  and not str(found[i].get('node', '')).startswith('own_building:row')]      # (a row of houses is a part of a big group: no group is its)
        if len(inside) == 1:
            owner[gi] = inside[0]
    # OB-2: a building an entry took is those groups, whatever the box of each says of its door (the door on the front of the lowest parts lies beyond the boxes of
    # the groups behind a porch: Cinnabar's Mansion kept two of six groups and lost the rest).
    for k, (i, _, _) in enumerate(moves):
        for g in found[i].get('own_groups', ()):
            if g in groups:
                owner[g] = k
    rects = {}
    for gi, k in owner.items():
        x0, x1, z0, z1 = gbox[gi]
        r = rects.get(k)
        rects[k] = (x0, x1, z0, z1) if r is None else (min(r[0], x0), max(r[1], x1), min(r[2], z0), max(r[3], z1))
    # BUG-268a6413: a spare door's groups move with it, but their box keeps no other group of the model (its building is building_of's, by
    # node). Saffron's Silph Co. door (5.3 cells from its entry) held a box whose middle is that of the group of every house of the town
    # (x 9..57): it stayed, and its houses at the town's edges stood cut by SF-5 where one walks.
    keeping = [r for k, r in rects.items() if moves[k][0] < drawn_n]
    for gi, vs in groups.items():
        if gi not in owner and not any(r[0] - 0.3 <= c[0] <= r[1] + 0.3 and r[2] - 0.3 <= c[1] <= r[3] + 0.3
                                       for r in keeping for c in [((gbox[gi][0] + gbox[gi][1]) / 2, (gbox[gi][2] + gbox[gi][3]) / 2)]):
            b = gbox[gi]
            report['buildings_without_door'].append(dict(group=gi, bbox=[round(c, 2) for c in b]))
            report['gone_parts'].extend((p['group'], p['first']) for p in all_parts if p['group'] == gi)
            log(f'{map_id}: building part (group {gi}) at x {b[0]:.1f}..{b[1]:.1f} z {b[2]:.1f}..{b[3]:.1f} has no door found: left where it is')
    # OB-7: what goes goes whole. The groups of a building no door holds are one building where their boxes touch; every part of it goes with it (its other
    # kinds too: the Mansion's ivy hangs under its node and is of kind ground), and the importer judges the building's box middle against the map, not each part's.
    gone_groups = sorted({g for g, _ in report['gone_parts'] if g in groups and g not in owner and not any(
        r[0] - 0.3 <= (gbox[g][0] + gbox[g][1]) / 2 <= r[1] + 0.3 and r[2] - 0.3 <= (gbox[g][2] + gbox[g][3]) / 2 <= r[3] + 0.3
        for r in keeping)})
    sets = []
    for g in gone_groups:
        b = gbox[g]
        hit = [st for st in sets if any(st['box'][0] - 0.25 <= b[1] and b[0] - 0.25 <= st['box'][1] and st['box'][2] - 0.25 <= b[3] and b[2] - 0.25 <= st['box'][3] for _ in [0])]
        merged = dict(groups={g}, box=b)
        for st in hit:
            merged['groups'] |= st['groups']
            merged['box'] = (min(merged['box'][0], st['box'][0]), max(merged['box'][1], st['box'][1]), min(merged['box'][2], st['box'][2]), max(merged['box'][3], st['box'][3]))
            sets.remove(st)
        sets.append(merged)
    report['gone_buildings'] = []
    for st in sets:
        nodes = {'/'.join(p['path'].split('/')[:2]) for p in all_parts if p['group'] in st['groups']}
        keys = sorted({(p['group'], p['first']) for p in all_parts if p['group'] in st['groups'] or ('/'.join(p['path'].split('/')[:2]) in nodes and '/' in p['path'] and not is_door(p) and not is_building(p) and not is_sign(p, cave))})
        report['gone_buildings'].append(dict(groups=sorted(st['groups']), box=[round(c, 2) for c in st['box']], keys=keys))
    # Signs: parts clustered into pieces, each piece onto the nearest FireRed sign cell.
    sign_parts = [p for p in all_parts if is_sign(p, cave)]
    pieces = []
    for p in sign_parts:
        b = _bbox(p['verts'])
        for piece in pieces:
            bb = piece['bbox']
            if b[0] <= bb[1] + 0.4 and b[1] >= bb[0] - 0.4 and b[2] <= bb[3] + 0.4 and b[3] >= bb[2] - 0.4:
                piece['parts'].append(id(p))
                piece['bbox'] = (min(bb[0], b[0]), max(bb[1], b[1]), min(bb[2], b[2]), max(bb[3], b[3]))
                break
        else:
            pieces.append(dict(bbox=b, parts=[id(p)]))
    cells = sign_cells(fm, cave)
    centres = [((pc['bbox'][0] + pc['bbox'][1]) / 2, (pc['bbox'][2] + pc['bbox'][3]) / 2) for pc in pieces]
    sign_pairs = _match(centres, cells, 2.5)
    sign_move = {}
    for i, pc in enumerate(pieces):
        if i in sign_pairs:
            cx, cz = cells[sign_pairs[i]]
            d = (cx - centres[i][0], cz - centres[i][1])
            report['signs'].append(dict(cell=[cx, cz], move=[round(d[0], 3), round(d[1], 3)]))
        else:
            d = None
            report['unmatched_signs'].append([round(c, 2) for c in centres[i]])
            report['gone_parts'].extend((p['group'], p['first']) for p in sign_parts if id(p) in pc['parts'])
        for pid in pc['parts']:
            sign_move[pid] = d

    for p in all_parts:
        if is_building(p) or is_door(p):
            cx, cz = p['centre']
            if any(r[0] - 0.3 <= cx <= r[1] + 0.3 and r[2] - 0.3 <= cz <= r[3] + 0.3 for r in rects.values()):
                report['placed_parts'].append((p['group'], p['first']))

    def shift(p):
        if id(p) in sign_move:
            if sign_move[id(p)] is not None:
                return sign_move[id(p)]
            # A sign piece with no FireRed sign cell near it stays with its building, if any.
        if not (is_building(p) or is_sign(p, cave)):
            return (0.0, 0.0)
        cx, cz = p['centre']
        for k, r in rects.items():
            if r[0] - 0.3 <= cx <= r[1] + 0.3 and r[2] - 0.3 <= cz <= r[3] + 0.3:
                return moves[k][1], moves[k][2]
        return (0.0, 0.0)
    report['sign_cells_without_piece'] = [list(c) for j, c in enumerate(cells) if j not in sign_pairs.values()]
    return shift, report


def shared_edge(a, b, conn):
    """Cells of map `a` along its edge with `b` (FireRed connection `conn` from a), each with b's cell beside it and
    whether both are open (walkable: not 'X' and not water)."""
    d, off = conn['direction'], conn['offset']
    wa, ha, wb, hb = len(a['tiles'][0]), len(a['tiles']), len(b['tiles'][0]), len(b['tiles'])
    if d in ('up', 'down'):
        za, zb = (0, hb - 1) if d == 'up' else (ha - 1, 0)
        pairs = [((x, za), (x - off, zb)) for x in range(wa) if 0 <= x - off < wb]
    else:
        xa, xb = (0, wb - 1) if d == 'left' else (wa - 1, 0)
        pairs = [((xa, z), (xb, z - off)) for z in range(ha) if 0 <= z - off < hb]
    out = []
    for ca, cb in pairs:
        open_a = a['tiles'][ca[1]][ca[0]] not in 'XW'
        open_b = b['tiles'][cb[1]][cb[0]] not in 'XW'
        out.append((ca, cb, open_a and open_b))
    return out


def edge_point(m, cell, direction):
    """The point on the map's outer edge at an edge cell, toward `direction`."""
    x, z = cell
    return {'up': (x, z - 0.5), 'down': (x, z + 0.5), 'left': (x - 0.5, z), 'right': (x + 0.5, z)}[direction]


OPPOSITE = {'up': 'down', 'down': 'up', 'left': 'right', 'right': 'left'}


def tri_samples(tri):
    (ax, _, az), (bx, _, bz), (cx, _, cz) = tri
    out = set()
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        return out
    for sx in range(math.floor((min(ax, bx, cx) + 0.5) * SUB), math.ceil((max(ax, bx, cx) + 0.5) * SUB) + 1):
        for sz in range(math.floor((min(az, bz, cz) + 0.5) * SUB), math.ceil((max(az, bz, cz) + 0.5) * SUB) + 1):
            px, pz = (sx + 0.5) / SUB - 0.5, (sz + 0.5) / SUB - 0.5
            l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
            l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
            if l1 >= 0 and l2 >= 0 and l1 + l2 <= 1:
                out.add((sx, sz))
    return out


# SF-5a: geometry stands on a cell one walks on only below head height: what lies lower than HEAD tiles above the
# ground there (and more than HIGH above it: not the ground itself). A crown overhanging a path above head height
# stands on nothing.
HEAD = 1.5
# D-617: the ONE clearance: the player's height (HEAD) plus a margin. A part wholly above it over a walkable cell is eaves and both the placement
# check and the gap report allow it; a part below it blocks, so the stand-in is shrunk or shifted (refused only if neither works).
CLEARANCE_MARGIN = 0.5
CLEARANCE = HEAD + CLEARANCE_MARGIN
OVERHEAD = CLEARANCE
# over-walked-clearance (BUG-2601b098, BUG-f7011e49): outdoors too a thing is over a walked cell up to the one clearance (RED is 1.65, HEAD 1.5 let her
# cap stand in a canopy that counted as nothing). Every "does it stand on a cell one walks on" reads this top: the samplers below and area_rules.
WALK_TOP = CLEARANCE
_lattice = {}


def low_points(tri, lo, hi, step=0.1):
    """Points spread over a triangle (about `step` apart) whose height lies between `lo` and `hi`: [(sample x,
    sample z, height)]."""
    import numpy as np
    ys = [v[1] for v in tri]
    if max(ys) <= lo or min(ys) >= hi:
        return []
    a, b, c = (np.array(v, dtype=float) for v in tri)
    edge = max(np.linalg.norm(b - a), np.linalg.norm(c - b), np.linalg.norm(a - c))
    n = int(max(1, min(48, math.ceil(edge / step))))
    if n not in _lattice:
        _lattice[n] = np.array([(i / n, j / n) for i in range(n + 1) for j in range(n + 1 - i)], dtype=float)
    uv = _lattice[n]
    pts = a + np.outer(uv[:, 0], b - a) + np.outer(uv[:, 1], c - a)
    pts = pts[(pts[:, 1] > lo) & (pts[:, 1] < hi)]
    sx = np.floor((pts[:, 0] + 0.5) * SUB).astype(int)
    sz = np.floor((pts[:, 2] + 0.5) * SUB).astype(int)
    return list(zip(sx.tolist(), sz.tolist(), pts[:, 1].tolist()))


def _edge_steps(tri, step):
    """ceil(longest edge / step), at least 1, at most 48: what low_samples uses for the lattice size. Plain floats decide it unless the
    quotient is within 1e-6 of a whole number (where the last bit of numpy's own norm could tip the ceiling): then numpy's norm decides, as before."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    ux, uy, uz, vx, vy, vz, wx, wy, wz = bx - ax, by - ay, bz - az, cx - bx, cy - by, cz - bz, ax - cx, ay - cy, az - cz
    t = max(math.sqrt(ux * ux + uy * uy + uz * uz), math.sqrt(vx * vx + vy * vy + vz * vz), math.sqrt(wx * wx + wy * wy + wz * wz)) / step
    if abs(t - round(t)) < 1e-6:
        import numpy as np
        a, b, c = (np.array(v, dtype=float) for v in tri)
        t = max(np.linalg.norm(b - a), np.linalg.norm(c - b), np.linalg.norm(a - c)) / step
    return int(max(1, min(48, math.ceil(t))))


def low_samples(tri, g, head=WALK_TOP, step=0.1, high=HIGH):
    """The 4 x 4-per-cell samples where a triangle (tiles) lies between HIGH and `head` above the ground height `g`:
    points spread over the triangle (about `step` apart) are kept where their own height is in that band, so a
    wall's foot, a trunk or a rock counts and the part of a crown above head height does not. (The same points and the same arithmetic per
    point as the numpy version it replaced, test_world_fit_speed: a + u * (b - a) + v * (c - a), one coordinate at a time, the height first.)"""
    ys = [v[1] - g for v in tri]
    if max(ys) <= high or min(ys) >= head:
        return set()
    import numpy as np
    tri = [tuple(float(x) for x in v) for v in tri]
    n = _edge_steps(tri, step)
    if (n,) not in _lattice:                                  # the columns of the same lattice low_points keeps under n (a pure function of n)
        uv = [(i / n, j / n) for i in range(n + 1) for j in range(n + 1 - i)]
        _lattice[(n,)] = (np.array([p[0] for p in uv], dtype=float), np.array([p[1] for p in uv], dtype=float))
    u, v = _lattice[(n,)]
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    py = ay + u * (by - ay) + v * (cy - ay)
    keep = np.nonzero(((py - g) > high) & ((py - g) < head))[0]
    if not len(keep):
        return set()
    u, v = u[keep], v[keep]
    px = ax + u * (bx - ax) + v * (cx - ax)
    pz = az + u * (bz - az) + v * (cz - az)
    sx = np.floor((px + 0.5) * SUB).astype(int)
    sz = np.floor((pz + 0.5) * SUB).astype(int)
    return set(zip(sx.tolist(), sz.tolist()))


def low_samples_many(tris, gs, head=WALK_TOP, step=0.1, chunk=256):
    """`low_samples` of many triangles at once: (sx, sz), two int arrays, the sample points of every triangle given (`tris`: (T, 3, 3) float array of
    (x, y, z) corners, `gs`: (T,) the ground heights), each triangle's points in turn, a point that two triangles share twice. The caller has dropped the
    triangles `low_samples` would pass over (not wholly above HIGH, or wholly at `head` or above). The same points: the lattice of the same size per triangle
    (`_edge_steps`' own arithmetic on arrays, and its own function for a triangle whose quotient is within 1e-6 of a whole number), the same arithmetic
    per point in the same order (a + u * (b - a) + v * (c - a), one coordinate at a time, no fused step), the same band test and floor; only the
    work is shared between triangles (test_low_samples_many)."""
    import numpy as np
    T = len(tris)
    if not T:
        return np.zeros(0, dtype=int), np.zeros(0, dtype=int)
    A, B, C = tris[:, 0], tris[:, 1], tris[:, 2]
    u_, v_, w_ = B - A, C - B, A - C
    longest = np.maximum(np.maximum(np.sqrt(u_[:, 0] * u_[:, 0] + u_[:, 1] * u_[:, 1] + u_[:, 2] * u_[:, 2]),
                                    np.sqrt(v_[:, 0] * v_[:, 0] + v_[:, 1] * v_[:, 1] + v_[:, 2] * v_[:, 2])),
                         np.sqrt(w_[:, 0] * w_[:, 0] + w_[:, 1] * w_[:, 1] + w_[:, 2] * w_[:, 2])) / step
    n = np.clip(np.ceil(longest), 1, 48).astype(int)
    for i in np.nonzero(np.abs(longest - np.round(longest)) < 1e-6)[0].tolist():
        n[i] = _edge_steps([tuple(float(x) for x in v) for v in tris[i]], step)
    xs, zs = [], []
    for size in np.unique(n).tolist():
        if (size,) not in _lattice:
            uv = [(i / size, j / size) for i in range(size + 1) for j in range(size + 1 - i)]
            _lattice[(size,)] = (np.array([p[0] for p in uv], dtype=float), np.array([p[1] for p in uv], dtype=float))
        u, v = _lattice[(size,)]
        which = np.nonzero(n == size)[0]
        for at in range(0, len(which), chunk):
            idx = which[at:at + chunk]
            a, b, c, g = A[idx], B[idx], C[idx], gs[idx][:, None]
            py = a[:, 1:2] + u[None, :] * (b[:, 1:2] - a[:, 1:2]) + v[None, :] * (c[:, 1:2] - a[:, 1:2])
            keep = ((py - g) > HIGH) & ((py - g) < head)
            if not keep.any():
                continue
            px = a[:, 0:1] + u[None, :] * (b[:, 0:1] - a[:, 0:1]) + v[None, :] * (c[:, 0:1] - a[:, 0:1])
            pz = a[:, 2:3] + u[None, :] * (b[:, 2:3] - a[:, 2:3]) + v[None, :] * (c[:, 2:3] - a[:, 2:3])
            xs.append(np.floor((px[keep] + 0.5) * SUB).astype(int))
            zs.append(np.floor((pz[keep] + 0.5) * SUB).astype(int))
    if not xs:
        return np.zeros(0, dtype=int), np.zeros(0, dtype=int)
    return np.concatenate(xs), np.concatenate(zs)


def low_samples_split(tris, gs, head=WALK_TOP, step=0.1, chunk=256):
    """`low_samples_many`'s points, kept apart by triangle: [(sx, sz)] one pair of int arrays per triangle given, in the order `low_samples` meets its points (the lattice's order), so
    `set(zip(sx.tolist(), sz.tolist()))` is the very set `low_samples` returns for it, made by the same inserts. The caller has dropped the triangles `low_samples` would pass
    over, as for `low_samples_many` (same arithmetic per point; test_low_samples_split)."""
    import numpy as np
    T = len(tris)
    out = [None] * T
    if not T:
        return out
    A, B, C = tris[:, 0], tris[:, 1], tris[:, 2]
    u_, v_, w_ = B - A, C - B, A - C
    longest = np.maximum(np.maximum(np.sqrt(u_[:, 0] * u_[:, 0] + u_[:, 1] * u_[:, 1] + u_[:, 2] * u_[:, 2]),
                                    np.sqrt(v_[:, 0] * v_[:, 0] + v_[:, 1] * v_[:, 1] + v_[:, 2] * v_[:, 2])),
                         np.sqrt(w_[:, 0] * w_[:, 0] + w_[:, 1] * w_[:, 1] + w_[:, 2] * w_[:, 2])) / step
    n = np.clip(np.ceil(longest), 1, 48).astype(int)
    for i in np.nonzero(np.abs(longest - np.round(longest)) < 1e-6)[0].tolist():
        n[i] = _edge_steps([tuple(float(x) for x in v) for v in tris[i]], step)
    empty = np.zeros(0, dtype=int)
    for size in np.unique(n).tolist():
        if (size,) not in _lattice:
            uv = [(i / size, j / size) for i in range(size + 1) for j in range(size + 1 - i)]
            _lattice[(size,)] = (np.array([p[0] for p in uv], dtype=float), np.array([p[1] for p in uv], dtype=float))
        u, v = _lattice[(size,)]
        which = np.nonzero(n == size)[0]
        for at in range(0, len(which), chunk):
            idx = which[at:at + chunk]
            a, b, c, g = A[idx], B[idx], C[idx], gs[idx][:, None]
            py = a[:, 1:2] + u[None, :] * (b[:, 1:2] - a[:, 1:2]) + v[None, :] * (c[:, 1:2] - a[:, 1:2])
            keep = ((py - g) > HIGH) & ((py - g) < head)
            px = a[:, 0:1] + u[None, :] * (b[:, 0:1] - a[:, 0:1]) + v[None, :] * (c[:, 0:1] - a[:, 0:1])
            pz = a[:, 2:3] + u[None, :] * (b[:, 2:3] - a[:, 2:3]) + v[None, :] * (c[:, 2:3] - a[:, 2:3])
            SX = np.floor((px + 0.5) * SUB).astype(int)
            SZ = np.floor((pz + 0.5) * SUB).astype(int)
            for r, i in enumerate(idx.tolist()):
                m = keep[r]
                out[i] = (SX[r][m], SZ[r][m]) if m.any() else (empty, empty)
    return out


def cover(tris, ground, width, height):
    """Share of each cell (rows of `width`) covered by triangles standing more than HIGH above the ground there.
    `tris`: [(x, y, z) * 3] in tiles; `ground(x, z)`: the ground's height."""
    samples = set()
    for tri in tris:
        top = max(v[1] for v in tri)
        cx, cz = sum(v[0] for v in tri) / 3, sum(v[2] for v in tri) / 3
        if top - ground(cx, cz) > HIGH:
            samples |= tri_samples(tri)
    grid = [[0] * width for _ in range(height)]
    for sx, sz in samples:
        x, z = sx // SUB, sz // SUB
        if 0 <= x < width and 0 <= z < height:
            grid[z][x] += 1
    return [[round(n / (SUB * SUB), 2) for n in row] for row in grid]


# glTF reading (positions only, node transforms applied), as the game places the file

def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def mesh_matrix(data):
    """The matrix that places the first mesh of a binary glTF (its node's and every parent's): a thing's file has its meshes under one root."""
    n = struct.unpack_from('<I', data, 12)[0]
    nodes = json.loads(data[20:20 + n])['nodes']
    parent = {c: i for i, nd in enumerate(nodes) for c in nd.get('children', [])}
    i = next(i for i, nd in enumerate(nodes) if 'mesh' in nd)
    out = node_matrix(nodes[i])
    while i in parent:
        i = parent[i]
        out = mat_mul(node_matrix(nodes[i]), out)
    return out


def node_matrix(n):
    if 'matrix' in n:
        m = n['matrix']
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    tx, ty, tz = n.get('translation', [0, 0, 0])
    qx, qy, qz, qw = n.get('rotation', [0, 0, 0, 1])
    sx, sy, sz = n.get('scale', [1, 1, 1])
    r = [[1 - 2 * (qy * qy + qz * qz), 2 * (qx * qy - qz * qw), 2 * (qx * qz + qy * qw)],
         [2 * (qx * qy + qz * qw), 1 - 2 * (qx * qx + qz * qz), 2 * (qy * qz - qx * qw)],
         [2 * (qx * qz - qy * qw), 2 * (qy * qz + qx * qw), 1 - 2 * (qx * qx + qy * qy)]]
    return [[r[0][0] * sx, r[0][1] * sy, r[0][2] * sz, tx], [r[1][0] * sx, r[1][1] * sy, r[1][2] * sz, ty],
            [r[2][0] * sx, r[2][1] * sy, r[2][2] * sz, tz], [0, 0, 0, 1]]


PARSES = 0                # how many files were really read (a test counts them)
CACHE_AGE = 3.0           # a file written this recently is never kept: two writes can share one file time (the clock ticks in milliseconds), a file older than this cannot
CACHE_MAX = 1200000       # triangles kept at most (about 375 MB; Saffron's scenes are 992,000, 13 maps have over 400,000: test_import_speed measures a kept triangle); what was kept first stays
_kept = threading.local()


class kept_parses(contextlib.ContextDecorator):
    """`with kept_parses():` the files this thread reads inside the block are parsed once each when they have not changed (import-hot-spots: the water pass of
    one map read every file about nine times). Nothing is kept outside a block, and the block's entries are dropped when it ends, so no state passes from one
    map to the next, in a worker that does many maps or in two threads (the state is the thread's own). Only the water pass of a map uses it: a map part reads
    no file twice.

    A block inside a block keeps to the outer one's entries (12-22: every step of a map's wet rules, and its border cuts, is one block). As a decorator each
    call is a block of its own."""

    def _recreate_cm(self):
        return type(self)()

    def __enter__(self):
        self.before = getattr(_kept, 'cache', None)
        if self.before is None:
            _kept.cache = {}
        return self

    def __exit__(self, *exc):
        _kept.cache = self.before


def forget():
    """Drop what the open block holds (a pass that goes on to another map inside one block calls this at its start)."""
    if getattr(_kept, 'cache', None) is not None:
        _kept.cache.clear()


def glb_triangles(path, materials=False, pictures=False, standing=True, only=None):
    """[(node name path, [(x, y, z) * 3])] for every triangle, in the file's world (no map origin).

    Inside `kept_parses()` a file that has not changed for CACHE_AGE seconds is parsed once (key: path, size, mtime_ns, the two flags): a changed size or file time
    parses it again, a file written moments ago is never kept. What is handed out is the caller's own: a new list and new triangle lists."""
    # `standing=False`: without the primitives of a standing piece (scenery_kinds.standing_piece: a tree, hedge or boulder), which are never made (Berry Forest's
    # fills: 2,090,201 triangles of trees, more than is kept, parsed again by every read of the water step only to be skipped).
    # `only(material's own name)`, a module's own function: the primitives it refuses are never made either.
    cache = getattr(_kept, 'cache', None)
    if cache is None or glb_stage.staged(path):
        return _read_triangles(path, materials, pictures, standing, only)
    try:
        st = os.stat(path)
    except OSError:
        return _read_triangles(path, materials, pictures, standing, only)
    key = (os.path.abspath(path), st.st_size, st.st_mtime_ns, bool(materials), bool(pictures), bool(standing), only)
    got = cache.get(key)
    if got is None:
        for k in [k for k in cache if k[0] == key[0] and k[1:3] != key[1:3]]:
            del cache[k]                      # the file was written since: its older entry is let go
        got = _read_triangles(path, materials, pictures, standing, only)
        if time.time_ns() - st.st_mtime_ns <= CACHE_AGE * 1e9:
            return got
        # What does not fit beside what is kept is not kept (a map's fills: 758,000 triangles): the steps read the files in the same order round after round, so
        # dropping the oldest for the newest read every file again each round. Nobody else holds this list: it is handed out as it is, not copied.
        if sum(len(v) for v in cache.values()) + len(got) > CACHE_MAX:
            return got
        cache[key] = got
    if materials:
        return [(n, m, list(t)) for n, m, t in got]
    return [(n, list(t)) for n, t in got]


@step_clock.tally('glb read')
def _read_triangles(path, materials=False, pictures=False, standing=True, only=None):
    """The parse itself (see glb_triangles)."""
    global PARSES
    PARSES += 1
    # numpy (the water pass spent 37% of a map here): the accessors come out as arrays and the node matrix is applied in float64 in the order the
    # per-vertex sum always had (((m0 x + m1 y) + m2 z) + m3), so every coordinate is the same float as before.
    b = glb_stage.read(path)
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    bin_start = 20 + n + 8
    def acc(i):
        a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]
        off = bin_start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        comp = {'SCALAR': 1, 'VEC3': 3}[a['type']]
        fmt = {5126: '<f4', 5125: '<u4', 5123: '<u2', 5121: 'u1'}[a['componentType']]
        size = np.dtype(fmt).itemsize
        stride = v.get('byteStride', size * comp)
        if a['count'] and off + (a['count'] - 1) * stride + comp * size > len(b):
            raise struct.error('unpack_from requires a buffer of at least %d bytes' % (off + (a['count'] - 1) * stride + comp * size))
        return np.ndarray((a['count'], comp), dtype=fmt, buffer=b, offset=off, strides=(stride, size))
    out = []
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]], '') for r in roots]
    while stack:
        i, parent, names = stack.pop()
        nd = j['nodes'][i]
        m = mat_mul(parent, node_matrix(nd))
        names = names + '/' + nd.get('name', '')
        if 'mesh' in nd:
            for p in j['meshes'][nd['mesh']]['primitives']:
                if not standing and 'material' in p and scenery_kinds.standing_piece(j['materials'][p['material']].get('name', '').split('|')[0]) is not None:
                    continue
                if only is not None and not only(j['materials'][p['material']].get('name', '').split('|')[0] if 'material' in p else ''):
                    continue
                v = acc(p['attributes']['POSITION']).astype(np.float64)
                x, y, z = v[:, 0], v[:, 1], v[:, 2]
                cols = [m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)]
                pos = list(zip(cols[0].tolist(), cols[1].tolist(), cols[2].tolist()))
                idx = acc(p['indices'])[:, 0].tolist() if 'indices' in p else list(range(len(pos)))
                if materials:
                    mat = j['materials'][p['material']].get('name', '') if 'material' in p else ''
                    label = mat if pictures else mat.split('|')[0]
                for t in range(0, len(idx) - 2, 3):
                    tri = [pos[idx[t]], pos[idx[t + 1]], pos[idx[t + 2]]]
                    if materials:
                        out.append((names, label, tri))
                    else:
                        out.append((names, tri))
        for c in nd.get('children', []):
            stack.append((c, m, names))
    return out




# Line pieces: a fence or a sign is thin by nature, so it shows its cell by standing in it, not by covering half
# of it (decision of the world fixes: WR-2's "half covered" is for trees, walls and buildings).
FENCES = (0xe7, 0xec, 0xed, 0x284, 0x287)  # scenery_fit.rs FENCES
REACH = 2.0  # scenery_fit.rs REACH


def fence_runs(fm):
    """FireRed's fence runs (scenery_fit::runs): rows first; a lone cell is a row unless fence goes on above or
    below it. Each run: (along_x, line, from, to)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    rails = fm.get('rails') or ()      # R17: a lane map's rails (lane_fit.rail_cells) are fence, whatever their metatile
    def fence(x, z):
        return 0 <= x < w and 0 <= z < h and fm['tiles'][z][x] == 'X' and ((fm['cells'][z * w + x] & 0x3ff) in FENCES or (x, z) in rails)
    out = []
    for z in range(h):
        x = 0
        while x < w:
            if fence(x, z):
                start = x
                while x + 1 < w and fence(x + 1, z):
                    x += 1
                lone = start == x and (fence(x, z - 1) or fence(x, z + 1))
                if not lone:
                    out.append((True, z, start, x))
            x += 1
    def in_row(x, z):
        return any(r[0] and r[1] == z and r[2] <= x <= r[3] for r in out)
    for x in range(w):
        z = 0
        while z < h:
            if fence(x, z) and not in_row(x, z):
                start = z
                while z + 1 < h and fence(x, z + 1) and not in_row(x, z + 1):
                    z += 1
                out.append((False, x, start, z))
            z += 1
    return out


def best_run(part, runs):
    """scenery_fit::best_run: the run a fence part (along_x, line, start, end) is fitted onto, or None."""
    best = None
    for i, r in enumerate(runs):
        if r[0] != part[0]:
            continue
        a, b = r[2] - 0.5, r[3] + 0.5
        gap = a - part[3] if part[3] < a else (part[2] - b if part[2] > b else 0.0)
        d = gap + abs(r[1] - part[1])
        if d <= REACH and (best is None or d < best[0]):
            best = (d, i)
    return None if best is None else best[1]


def line_pieces(fm, node_tris, cave=False):
    """The cells a fence or a sign of the area shows (as the game places them: scenery_fit fits each fence mesh onto
    its FireRed run; a sign stands on its cell). `node_tris`: [(node path, triangle)] of the area's scenes."""
    boxes = {}
    for path, tri in node_tris:
        name = path.lower()
        kind = 'fence' if 'fence' in name else ('sign' if ('signboard' in name or any(k in name for k in SIGN_NODES)) else None)
        if kind is None:
            continue
        t = [min(v[0] for v in tri), max(v[0] for v in tri), min(v[2] for v in tri), max(v[2] for v in tri)]
        # A fence is fitted mesh by mesh (scenery_fit); a node may hold several signs (two mailboxes), each a
        # cluster of its own.
        pieces = boxes.setdefault((kind, path), [])
        if kind == 'fence':
            if not pieces:
                pieces.append(list(t))
            near = pieces[0]
        else:
            near = next((b for b in pieces if t[0] <= b[1] + 0.3 and t[1] >= b[0] - 0.3 and t[2] <= b[3] + 0.3 and t[3] >= b[2] - 0.3), None)
            if near is None:
                pieces.append(list(t))
                near = pieces[-1]
        near[0], near[1], near[2], near[3] = min(near[0], t[0]), max(near[1], t[1]), min(near[2], t[2]), max(near[3], t[3])
    runs = fence_runs(fm)
    cells = set()
    signs = sign_cells(fm, cave)
    for (kind, _), pieces in boxes.items():
        for x0, x1, z0, z1 in pieces:
            if kind == 'fence':
                along_x = x1 - x0 >= z1 - z0
                part = (along_x, (z0 + z1) / 2, x0, x1) if along_x else (along_x, (x0 + x1) / 2, z0, z1)
                i = best_run(part, runs)
                if i is not None:
                    r = runs[i]
                    cells |= {(x, r[1]) if r[0] else (r[1], x) for x in range(r[2], r[3] + 1)}
            else:
                cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
                cells |= {c for c in signs if abs(c[0] - cx) <= 0.5 and abs(c[1] - cz) <= 0.5}
    return cells


# WR-8: the same ground looks the same across a seam. The game draws FireRed's own ground (and a model's missing
# ground) with the kit's grass picture (import_letsgo_kit.py copies it from the area's textures); a map drawn by its
# own model has its own ground pictures and vertex colours. The edge tint is how the model's ground looks along an
# edge against the kit grass (per colour channel, linear light): the game multiplies the kit grass by it there and
# blends it out over the rows nearest the seam on the other side.
KIT_GRASS = 'grass01_com'
LG_GAIN = 0.93  # letsgo_material.rs TUNE.z: the overall gain Let's Go's field materials are drawn with


def _linear(c):
    c = c / 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


_mean_cache = {}


def picture_mean(path):
    """A picture's mean colour in linear light."""
    if path not in _mean_cache:
        from PIL import Image
        img = Image.open(path).convert('RGB').resize((32, 32))
        px = list(img.getdata())
        _mean_cache[path] = tuple(sum(_linear(p[k]) for p in px) / len(px) for k in range(3))
    return _mean_cache[path]


def grass_face_factor(sampler):
    """What a ground triangle adds to an area's grass colour, per channel: [1, 1, 1] (its picture at its own colour) for a triangle the
    ground shader draws with its grass picture, None for any other. On a ground shader the vertex colour is a blend mask (red is the
    soil's weight), not a tint, so it is never multiplied in, and a triangle that mixes soil in is not grass. The one rule both the
    edge tints and the area's ground colour (ground_sums) measure by."""
    return [1.0, 1.0, 1.0] if sampler == 'GrassTex01' else None


def edge_tints(m, root, fm, maps, texdir, decode, choose, tex_name, is_ground, band=1.5):
    """For each FireRed connection of a map drawn by its own model: the tint of its ground along that edge (over the
    cells open in both maps, `band` tiles deep), against the kit grass. {direction: [r, g, b]}."""
    import os
    tx, tz, s = root
    kit = picture_mean(os.path.join(texdir, KIT_GRASS + '.png'))
    out = {}
    for c in fm['connections']:
        nb = maps.get(c['map'])
        if nb is None or nb.get('indoor'):
            continue
        cells = [a for a, _, both in shared_edge(fm, nb, c) if both]
        if not cells:
            continue
        d = c['direction']
        def measure(reach):
            def inside(x, z):
                if d in ('up', 'down'):
                    near = any(abs(x - cx) <= 0.5 for cx, _ in cells)
                    depth = (z + 0.5) if d == 'up' else (len(fm['tiles']) - 0.5 - z)
                else:
                    near = any(abs(z - cz) <= 0.5 for _, cz in cells)
                    depth = (x + 0.5) if d == 'left' else (len(fm['tiles'][0]) - 0.5 - x)
                return near and 0 <= depth <= reach
            total, acc = 0.0, [0.0, 0.0, 0.0]
            for grp in m['groups']:
                mesh = m['meshes'][grp['mesh']]
                n, cols = decode(mesh)
                pos = [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]]
                nrm = cols.get(1)
                colr = [cc[0] / 255.0 for cc in cols.get(7, [(0, 0, 0, 0)] * n)]
                for poly in mesh['polys']:
                    mat = m['materials'][poly['material']]
                    if not is_ground(mat['name'] or '') or not (mat['shader'] or '').startswith('FieldGroundShader'):
                        continue
                    f = poly['faces']
                    for t in range(0, len(f) - 2, 3):
                        a, b, cc = f[t], f[t + 1], f[t + 2]
                        cx, cz = (pos[a][0] + pos[b][0] + pos[cc][0]) / 3, (pos[a][2] + pos[b][2] + pos[cc][2]) / 3
                        if not inside(cx, cz):
                            continue
                        area = abs((pos[b][0] - pos[a][0]) * (pos[cc][2] - pos[a][2]) - (pos[cc][0] - pos[a][0]) * (pos[b][2] - pos[a][2])) / 2
                        if area <= 0:
                            continue
                        tn = (nrm[a][1] + nrm[b][1] + nrm[cc][1]) / 3 if nrm else 1.0
                        sampler, _ = choose(mat['shader'], mat, m, tn, (colr[a] + colr[b] + colr[cc]) / 3)
                        vc = grass_face_factor(sampler)
                        if vc is None:
                            continue
                        name = tex_name(m, mat, sampler) if sampler else None
                        path = os.path.join(texdir, name + '.png') if name else None
                        if not path or not os.path.exists(path):
                            continue
                        tex = picture_mean(path)
                        for k in range(3):
                            acc[k] += area * tex[k] * vc[k]
                        total += area
            return total, acc
        # 0.17.2: where the model has no ground along this edge (Route 17's north end: Let's Go's road starts 21 rows in), the tint is
        # that of the model's ground NEAREST the edge: the band is widened until it holds some, never left to another edge's look.
        span = len(fm['tiles']) if d in ('up', 'down') else len(fm['tiles'][0])
        reach = band
        total, acc = measure(reach)
        while total <= 0 and reach < span:
            reach = min(span, reach * 2)
            total, acc = measure(reach)
        if total > 0:
            out[d] = [round(LG_GAIN * acc[k] / total / max(kit[k], 1e-4), 3) for k in range(3)]
    return out


SOIL = 'soil01_com'


def ground_sums(m, root, texdir, decode, choose, tex_name, is_ground, grass_only=False):
    """The model's ground faces as (sum of area * picture colour * vertex colour per channel, total area): what floor_tint and
    area_ground_tint average (the sums of several models add). `grass_only`: only the triangles the ground shader draws with its grass
    picture, at the picture's own colour: on a ground shader the vertex colour is a blend mask (red is the soil's weight), not a tint, so
    multiplying by it turned an area's lawn pink."""
    import os
    tx, tz, s = root
    total, acc = 0.0, [0.0, 0.0, 0.0]
    for grp in m['groups']:
        mesh = m['meshes'][grp['mesh']]
        n, cols = decode(mesh)
        pos = [(p[0] * s + tx, p[1] * s, p[2] * s + tz) for p in cols[0]]
        nrm = cols.get(1)
        colr = [cc[0] / 255.0 for cc in cols.get(7, [(0, 0, 0, 0)] * n)]
        for poly in mesh['polys']:
            mat = m['materials'][poly['material']]
            if not is_ground(mat['name'] or '') or not (mat['shader'] or '').startswith('FieldGroundShader'):
                continue
            f = poly['faces']
            for t in range(0, len(f) - 2, 3):
                a, b, cc = f[t], f[t + 1], f[t + 2]
                area = abs((pos[b][0] - pos[a][0]) * (pos[cc][2] - pos[a][2]) - (pos[cc][0] - pos[a][0]) * (pos[b][2] - pos[a][2])) / 2
                if area <= 0:
                    continue
                tn = (nrm[a][1] + nrm[b][1] + nrm[cc][1]) / 3 if nrm else 1.0
                sampler, _ = choose(mat['shader'], mat, m, tn, (colr[a] + colr[b] + colr[cc]) / 3)
                if grass_only and sampler != 'GrassTex01':
                    continue
                name = tex_name(m, mat, sampler) if sampler else None
                path = os.path.join(texdir, name + '.png') if name else None
                if not path or not os.path.exists(path):
                    continue
                tex = picture_mean(path)
                vc = [1.0] * 3 if grass_only else [sum((cols[7][v][k] / 255.0 if 7 in cols else 1.0) for v in (a, b, cc)) / 3 for k in range(3)]
                for k in range(3):
                    acc[k] += area * tex[k] * vc[k]
                total += area
    return acc, total


def floor_tint(m, root, texdir, decode, choose, tex_name, is_ground):
    """D-505: a cave's own floor colour against the kit's soil picture (per colour channel, linear light), over all the ground faces the
    model draws: the game multiplies the soil it fills a ladder's opening with by it, so the fill meets the model's floor. None where the
    soil picture or the ground is not there (the game keeps its fixed tint)."""
    import os
    soil_path = os.path.join(texdir, SOIL + '.png')
    if not os.path.exists(soil_path):
        return None
    ref = picture_mean(soil_path)
    acc, total = ground_sums(m, root, texdir, decode, choose, tex_name, is_ground)
    if total <= 0:
        return None
    return [round(LG_GAIN * acc[k] / total / max(ref[k], 1e-4), 3) for k in range(3)]


def area_ground_tint(sums, texdir):
    """0.17.1: the ground colour of a Let's Go area against the kit grass, from `sums` (ground_sums added over the area's models): the tint of
    the grass the game lays on a map whose ground is FireRed's own (the same measure as edge_tints). None where nothing was measured."""
    import os
    acc, total = sums
    path = os.path.join(texdir, KIT_GRASS + '.png')
    if total <= 0 or not os.path.exists(path):
        return None
    kit = picture_mean(path)
    return [round(LG_GAIN * acc[k] / total / max(kit[k], 1e-4), 3) for k in range(3)]


# M1 (build session's review): a building's drawn box is its model's footprint on the ground, overhangs included. A
# cell whose centre it holds, and a cell of FireRed's own house or lab it reaches into, is shown by the building, and no
# filler stands there.
BUILDING_MIN_AREA = 1.0  # tiles: a smaller cluster of building parts (a mailbox) is no building


def building_boxes(mat_tris):
    """The ground footprints (x0, x1, z0, z1) of the buildings drawn by an area's scenes, each with `top`, the highest point
    of its triangles (the roof's ridge, in the frame of the height grid: the triangles are those of the written models, as
    the game draws them): triangles of building materials (kind building in letsgo_kinds.json) clustered by touching boxes.
    D-862: the game's camera boom takes a building as solid up to its top and lifts the eye over the roof.
    `mat_tris`: [(node path, material, triangle)]. Returns [(x0, x1, z0, z1, top)]."""
    boxes = []
    for _, mat, tri in mat_tris:
        if not mat or scenery_kinds.kind(mat) != 'building':
            continue
        b = [min(v[0] for v in tri), max(v[0] for v in tri), min(v[2] for v in tri), max(v[2] for v in tri), max(v[1] for v in tri)]
        hit = [o for o in boxes if b[0] <= o[1] + 0.05 and b[1] >= o[0] - 0.05 and b[2] <= o[3] + 0.05 and b[3] >= o[2] - 0.05]
        for o in hit:
            boxes.remove(o)
            b = [min(b[0], o[0]), max(b[1], o[1]), min(b[2], o[2]), max(b[3], o[3]), max(b[4], o[4])]
        boxes.append(b)
    return [tuple(round(v, 3) for v in b) for b in boxes if (b[1] - b[0]) * (b[3] - b[2]) >= BUILDING_MIN_AREA]


def body_boxes(mats_by_scene):
    """CM-1: the ground footprints of the buildings' bodies: `building_boxes` of every scene but a cave mouth's (`mouth` in its
    manifest entry), whose cells stay the rock cells FireRed draws round the door. `mats_by_scene`: [(scene entry, [(node path,
    material, triangle)])]."""
    return building_boxes([t for s, ts in mats_by_scene if not s.get('mouth') for t in ts])


MOUTH_REACH = 0.25      # BUG-39d0632d: a way-in's drawn gate that reaches this far into a cell, both ways, stands on it


def mouth_door_cells(fm, mats_by_scene):
    """BUG-39d0632d: the cells of a warp's own row that the gate drawn at a way in (a scene with `mouth`) stands on. The gate draws its own walls there, so no
    stone is planted under it: a stone there stood out of the gate, in front of the door. {(x, z)}. The rock FireRed draws round the door in other rows stays
    (CM-1)."""
    boxes = building_boxes([t for s, ts in mats_by_scene if s.get('mouth') for t in ts])
    rows = {w['at'][1] for w in fm.get('warps', [])}
    return {(x, z) for z in rows for x in range(len(fm['tiles'][0])) for x0, x1, z0, z1, _top in boxes
            if min(x1, x + 0.5) - max(x0, x - 0.5) > MOUTH_REACH and min(z1, z + 0.5) - max(z0, z - 0.5) > MOUTH_REACH}


def tri_sample_lows(tri):
    """The fine-grid samples a triangle covers seen from above, each with the triangle's height at the sample's middle: {(sx, sz): y}. A wall seen edge on covers no sample from above: its
    footprint's samples (along the line it stands on) get the wall's lowest corner, its foot."""
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = tri
    out = {}
    d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
    if abs(d) < 1e-9:
        n = max(1, int(math.ceil(math.hypot(max(ax, bx, cx) - min(ax, bx, cx), max(az, bz, cz) - min(az, bz, cz)) * SUB * 2)))
        foot = min(ay, by, cy)
        pts = [(ax, az), (bx, bz), (cx, cz)]
        far = max(((p, q) for p in pts for q in pts), key=lambda pq: (pq[0][0] - pq[1][0]) ** 2 + (pq[0][1] - pq[1][1]) ** 2)
        for k in range(n + 1):
            t = k / n
            x, z = far[0][0] + (far[1][0] - far[0][0]) * t, far[0][1] + (far[1][1] - far[0][1]) * t
            out[(math.floor((x + 0.5) * SUB), math.floor((z + 0.5) * SUB))] = foot
        return out
    for sx in range(math.floor((min(ax, bx, cx) + 0.5) * SUB), math.ceil((max(ax, bx, cx) + 0.5) * SUB) + 1):
        for sz in range(math.floor((min(az, bz, cz) + 0.5) * SUB), math.ceil((max(az, bz, cz) + 0.5) * SUB) + 1):
            px, pz = (sx + 0.5) / SUB - 0.5, (sz + 0.5) / SUB - 0.5
            l1 = ((bz - cz) * (px - cx) + (cx - bx) * (pz - cz)) / d
            l2 = ((cz - az) * (px - cx) + (ax - cx) * (pz - cz)) / d
            if l1 >= 0 and l2 >= 0 and l1 + l2 <= 1:
                out[(sx, sz)] = l1 * ay + l2 * by + (1 - l1 - l2) * cy
    return out


PLAN_RISE = 0.25      # tiles: a face of a building's file that stands this high is part of the building, whatever its material is called


def building_plan(mat_tris):
    """The plan of the buildings drawn by an area's scenes on the fine grid: {(sx, sz): the lowest height the building has over that sample}, every sample (SUB to a cell, `tri_sample_lows`)
    that a triangle of building material covers seen from above (a roof, an eave, a floor) or stands on (a wall's foot). Inside the walls the lowest is the floor or the wall's foot; under an
    eave it is the eave's underside. Where `building_boxes` gives a rectangle, this gives the building's own shape (an L stays an L). `mat_tris`: as `building_boxes`."""
    out = {}
    for _, mat, tri in mat_tris:
        # BUG-16feee5f: a building's steps are called ground (block01); what rises off the ground in a building's file is the building's
        if mat and (scenery_kinds.kind(mat) == 'building' or max(p[1] for p in tri) > PLAN_RISE):
            for k, y in tri_sample_lows(tri).items():
                if k not in out or y < out[k]:
                    out[k] = y
    return out


def building_cells(fm, boxes):
    """The cells the buildings show: each whose centre a box holds, and each cell of FireRed's house and lab props that
    a box reaches into (the building stands on its own cells, WR-3). `boxes`: building_boxes' (x0, x1, z0, z1, top)."""
    out = set()
    props = [p for p in fm.get('props', []) if p.get('kind') in ('house', 'lab')]
    for z in range(len(fm['tiles'])):
        for x in range(len(fm['tiles'][0])):
            for x0, x1, z0, z1, _top in boxes:
                if x0 <= x <= x1 and z0 <= z <= z1:
                    out.add((x, z))
                elif (x0 < x + 0.5 and x1 > x - 0.5 and z0 < z + 0.5 and z1 > z - 0.5) and any(
                        p['at'][0] <= x < p['at'][0] + p['size'][0] and p['at'][1] <= z < p['at'][1] + p['size'][1] for p in props):
                    out.add((x, z))
    return out
