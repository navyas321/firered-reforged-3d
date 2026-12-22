"""BL-3282, BL-3283: the game's rule for a way into a building from outdoors, for the importer (src/doors.rs and
src/world_fill.rs `building_body` are the same rule in the game; test_door_rule.py pins both to the same cells).

A door's face stands on the edge of its warp cell; the walkable cells of a doorway beside a warp warp too (the game gives
them their neighbour's warp); behind the face stands FireRed's building, which the game draws with kit pieces where Let's Go
has no building of the entry's kind. The importer leaves Let's Go fills off those building cells.
"""
ARROWS = {0x62: (1, 0), 0x63: (-1, 0), 0x64: (0, -1), 0x65: (0, 1)}
MB_WARP_DOOR = 0x69
ALCOVE = 2
BODY_REACH = 5
BODY_DEEP = 8
FENCES = (0xe7, 0xec, 0xed, 0x284, 0x287)


def _size(fm):
    return len(fm['tiles'][0]), len(fm['tiles'])


def tile(fm, x, z):
    w, h = _size(fm)
    return 'X' if not (0 <= x < w and 0 <= z < h) else fm['tiles'][z][x]


def terrain_walkable(fm, x, z):
    w, h = _size(fm)
    return 0 <= x < w and 0 <= z < h and ((fm['cells'][z * w + x] >> 10) & 3) == 0


def way_in(fm, at):
    """The way the player walks into a warp's tile (doors.rs way_in)."""
    x, z = at
    w, h = _size(fm)
    b = fm['behaviors'][z * w + x]
    open_ = lambda x, z: 0 <= x < w and 0 <= z < h and tile(fm, x, z) not in 'XW'
    if b in ARROWS:
        return ARROWS[b]
    if b == MB_WARP_DOOR:
        return (0, -1)
    if tile(fm, x, z) == 'X':
        for d in ((0, 1), (0, -1), (-1, 0), (1, 0)):
            if open_(x + d[0], z + d[1]):
                return (-d[0], -d[1])
        return None
    for d in ((0, -1), (0, 1), (-1, 0), (1, 0)):
        if 0 <= x + d[0] < w and 0 <= z + d[1] < h and tile(fm, x + d[0], z + d[1]) == 'X':
            return d
    return None


def doorway_cells(fm, warps, indoor):
    """The walkable cells of a doorway beside a warp that are no warp (doors.rs doorway_cells): [(cell, index of the warp)].
    `warps`: the map's own warps [{'at', 'map'}]; `indoor(map id)`."""
    cells = {tuple(w['at']) for w in warps}
    out = []
    for i, w in enumerate(warps):
        if not indoor(w['map']):
            continue
        d = way_in(fm, tuple(w['at']))
        if d is None:
            continue
        side = (abs(d[1]), abs(d[0]))
        for s in (1, -1):
            step = (side[0] * s, side[1] * s)
            run, c, closed = [], (w['at'][0] + step[0], w['at'][1] + step[1]), False
            w_, h_ = _size(fm)
            while 0 <= c[0] < w_ and 0 <= c[1] < h_:
                if c in cells or not terrain_walkable(fm, *c):
                    closed = True
                    break
                run.append(c)
                if len(run) > ALCOVE:
                    break
                c = (c[0] + step[0], c[1] + step[1])
            if closed and run and all(
                    terrain_walkable(fm, c[0] - d[0], c[1] - d[1]) and not terrain_walkable(fm, c[0] + d[0], c[1] + d[1])
                    and not any(tuple(n['at']) == c for n in fm.get('npcs', [])) and not any(tuple(g['at']) == c for g in fm.get('signs', []))
                    and c not in [o[0] for o in out] for c in run):
                out.extend((c, i) for c in run)
    return out


def building_body(fm, span, into):
    """The building behind a door (world_fill.rs building_body): the blocked cells of FireRed's building from the cells
    behind the face and beside it in the face's row, over blocked cells that are no tree, fence or sign, no further than
    BODY_REACH along the face past the doorway's ends and BODY_DEEP behind it. `span`: the doorway's cells."""
    span = [tuple(c) for c in span]
    side = (abs(into[1]), abs(into[0]))
    dot = lambda c, v: c[0] * v[0] + c[1] * v[1]
    lo, hi = min(dot(c, side) for c in span), max(dot(c, side) for c in span)
    row = dot(span[0], into)
    trees = set(fm.get('tree_metatiles') or [])
    w, h = _size(fm)
    cells = {tuple(x['at']) for x in fm['warps']}

    def ok(c):
        if not (0 <= c[0] < w and 0 <= c[1] < h):
            return False
        a, t = dot(c, side), dot(c, into) - row
        mid = fm['cells'][c[1] * w + c[0]] & 0x3ff
        return (tile(fm, *c) == 'X' and not terrain_walkable(fm, *c) and c not in span and lo - BODY_REACH <= a <= hi + BODY_REACH
                and 0 <= t <= BODY_DEEP and mid not in trees and mid not in FENCES)
    body, todo = set(), []
    for s in span:
        todo += [(s[0] + into[0], s[1] + into[1]), (s[0] + side[0], s[1] + side[1]), (s[0] - side[0], s[1] - side[1])]
    while todo:
        c = todo.pop()
        if c in body or not ok(c):
            continue
        body.add(c)
        todo += [(c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1)]
    return body


def drawn_body_cells(fm, maps):
    """The cells of the bodies of every building FireRed puts a door to (an indoor warp, its doorway cells, `building_body`): the building as FireRed has it,
    whatever Let's Go's own building covers of it (Pallet's lab: 7 cells wide in FireRed, 5 in Let's Go)."""
    indoor = lambda mid: maps.get(mid, {}).get('indoor', False)
    extra = {}
    for c, i in doorway_cells(fm, fm['warps'], indoor):
        extra[c] = i
    out = set()
    for i, wp in enumerate(fm['warps']):
        if not indoor(wp['map']):
            continue
        into = way_in(fm, tuple(wp['at']))
        if into is None:
            continue
        out |= building_body(fm, [tuple(wp['at'])] + [c for c, j in extra.items() if j == i], into)
    return out


def bare_body_cells(fm, maps, cover):
    """cobble-all-maps (D-703; D-1277's pick for Pallet, extended to every map): the blocked stone cells of FireRed's building bodies (`drawn_body_cells`) that
    the map's `cover` (rows of 0..1, the share a Let's Go piece fills) leaves under half, as a sorted [(x, z)]. FireRed's building is wider than Let's Go's
    (Pallet's lab 7 cells, 5), or Let's Go has none there (a gate house, the Safari entrance): the game would stand its kit cube on each. A cube is a stone
    block for a rock or ledge tile, never a stand-in for a building's wall (D-703), so these cells get cover 1.0 and nothing drawn; they stay blocked. Only 'X'
    cells (a door cell is walked), only stone metatiles; a cell a model piece already covers (cover 0.5 or more) is not here."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':      # outdoors only: a room's or a cave's stone is its own rule
        return []
    w = len(fm['tiles'][0])
    stone = set(fm.get('stone_metatiles') or [])
    return sorted(c for c in drawn_body_cells(fm, maps)
                  if fm['tiles'][c[1]][c[0]] == 'X' and (fm['cells'][c[1] * w + c[0]] & 0x3ff) in stone and cover[c[1]][c[0]] < 0.5)


STONE_ACROSS, STONE_DEEP = 3, 6      # a stone cell this near a way in is its building's wall; farther, a town's stone is its cliff too


def building_wall_cells(fm, maps):
    """mounds-in-buildings: the blocked cells FireRed draws a building on (`drawn_body_cells`, without the cave mouths, whose body is cliff): a wall, a roof or a
    statue, of a stone metatile too (BUG-d4e4501a: a town's walls are its `stone_metatiles`, so a boulder stood at the front corner of Viridian's Mart and by
    Route 5's gate house). Where Let's Go's building is narrower than FireRed's, the fill takes no rock on one (area_rules.fill): a mound never stands for a wall
    (D-703, D-1277). Outdoors only."""
    if fm.get('indoor') or fm.get('map_type') == 'MAP_TYPE_UNDERGROUND':
        return set()
    built = dict(fm, warps=[w for w in fm.get('warps', []) if maps.get(w['map'], {}).get('map_type') != 'MAP_TYPE_UNDERGROUND'])
    w = len(fm['tiles'][0])
    stone = set(fm.get('stone_metatiles') or [])
    ways = [(tuple(wp['at']), way_in(built, tuple(wp['at']))) for wp in built['warps'] if maps.get(wp['map'], {}).get('indoor')]

    def by_the_door(c):      # the building round its own way in: STONE_ACROSS cells to each side of it, STONE_DEEP rows into it
        for (x, z), into in ways:
            if into is None:
                continue
            dx, dz = c[0] - x, c[1] - z
            deep, across = dx * into[0] + dz * into[1], abs(dx * into[1] - dz * into[0])
            if 0 <= deep <= STONE_DEEP and across <= STONE_ACROSS:
                return True
        return False
    return {c for c in drawn_body_cells(built, maps)
            if fm['tiles'][c[1]][c[0]] == 'X' and ((fm['cells'][c[1] * w + c[0]] & 0x3ff) not in stone or by_the_door(c))}


def _kit_bodies(fm, maps, no_building):
    """[(body cells, the cells straight behind the doorway)] of each entry of `no_building` the kit draws a building behind (kit_body_cells)."""
    indoor = lambda mid: maps.get(mid, {}).get('indoor', False)
    extra = {}
    for c, i in doorway_cells(fm, fm['warps'], indoor):
        extra[c] = i
    out = []
    for at in no_building:
        mine = [w for w in fm['warps'] if indoor(w['map']) and abs(w['at'][0] - at[0]) <= 1.01 and abs(w['at'][1] - at[1]) <= 1.01]
        if not mine:
            continue
        into = way_in(fm, tuple(mine[0]['at']))
        if into is None:
            continue
        span = [tuple(w['at']) for w in mine] + [c for c, i in extra.items() if fm['warps'][i] in mine]
        out.append((building_body(fm, span, into), {(c[0] + into[0], c[1] + into[1]) for c in span}))
    return out


def kit_body_cells(fm, maps, no_building):
    """The cells of the buildings the game draws with kit pieces: for each entry of `no_building` (the entry's middle, as the
    importer lists it), the body behind its doorway (its warp cells and the alcove cells beside them)."""
    out = set()
    for body, _ in _kit_bodies(fm, maps, no_building):
        out |= body
    return out


BESIDE_BUILDING = 1.5      # plain-blocks: a body with a cell this near (tiles) a Let's Go building's drawn box is that building's other side, not a plain body


def plain_body_cells(fm, maps, no_building, boxes):
    """plain-blocks (1.3.1): of the kit's building bodies (kit_body_cells), the cells of those that stand beside no building Let's Go drew (`boxes`: its buildings' ground
    boxes x0, x1, z0, z1): a plain body (the Safari Zone's way out, whose cells the game stood a 1.5 high slab on), minus the cells straight behind the doorway, which stay the
    door's own plain back. A body beside a drawn building (the Celadon Mansion's back door, Route 12's gate house) is a real building's wall: left as it is.
    -> the set of cells that take a low thing of the map's own."""
    out = set()
    for body, behind in _kit_bodies(fm, maps, no_building):
        if any(b[0] - BESIDE_BUILDING <= c[0] <= b[1] + BESIDE_BUILDING and b[2] - BESIDE_BUILDING <= c[1] <= b[3] + BESIDE_BUILDING for c in body for b in boxes):
            continue
        out |= body - behind
    return out
