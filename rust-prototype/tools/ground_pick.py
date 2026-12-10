"""Which metatile is a map's source-art ground (import_art): the one the player mostly stands on, on foot, that has a picture.

The walk is FireRed's own, over the whole world (so a way in by sea counts): from every place the player is put on a map (a warp's landing,
a dynamic warp's cell) he moves by the game's own rules, and water is crossed by SURF as src/surf.rs has it. Only cells he stands on FOOT
count for the ground; water cells are crossed, never counted. Waterfalls are not climbed (a map reached only up a waterfall is not
reached by this walk)."""
import collections

SIDE = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
OPPOSITE = {"up": "down", "down": "up", "left": "right", "right": "left"}
# include/constants/metatile_behaviors.h: MB_IMPASSABLE_* (0x30-0x37) block the sides they name (metatile_behavior.c MetatileBehavior_Is*Blocked),
# MB_JUMP_EAST/WEST/NORTH/SOUTH (0x38-0x3B) are the ledges.
BLOCKS = {"right": (0x30, 0x34, 0x36), "left": (0x31, 0x35, 0x37), "up": (0x32, 0x34, 0x35), "down": (0x33, 0x36, 0x37)}
LEDGE = {"right": 0x38, "left": 0x39, "up": 0x3A, "down": 0x3B}


MB_WATERFALL = 0x13
MB_FAST_WATER = 0x11
LAND = 3


def water(m, i):
    """A water cell as src/lib.rs Map::water has it: the terrain's water bit, the waterfall excepted."""
    return m["behaviors"][i] != MB_WATERFALL and bool(m["terrains"][i] & 2)


def dry(m, x, z):
    """Whether (x, z) of world map `m` can be stood on dry: collision 0 and not water (src/water_rule.rs seeds only such cells)."""
    i = z * len(m["tiles"][0]) + x
    return (m["cells"][i] >> 10) & 3 == 0 and not water(m, i)


def destination(maps, mid, x, z):
    """src/lib.rs World::destination: the cell (x, z) of map `mid`, or across the connection of the side it falls off to (the neighbour, its cell)."""
    m = maps[mid]
    w, h = len(m["tiles"][0]), len(m["tiles"])
    if 0 <= x < w and 0 <= z < h:
        return mid, x, z
    d = "up" if z < 0 else "down" if z >= h else "left" if x < 0 else "right"
    for c in m["connections"]:
        if c["direction"] != d:
            continue
        t = maps[c["map"]]
        tw, th = len(t["tiles"][0]), len(t["tiles"])
        nx, nz = {"up": (x - c["offset"], th + z), "down": (x - c["offset"], z - h),
                  "left": (tw + x, z - c["offset"]), "right": (x - w, z - c["offset"])}[d]
        if 0 <= nx < tw and 0 <= nz < th:
            return c["map"], nx, nz
    return None


def seeds(maps):
    """Where the player is put on a map by a way the game has: each warp's landing on its target map and each dynamic warp's cell, on the map. A door's own cell is a wall he is put on and walks out of; a landing on water is surfing (src/surf.rs keep; FallWarpEffect_7 for Seafoam B3F and B4F). A hand-set spawn (where a test or a tour puts him) is no way in."""
    out = []
    for m in maps.values():
        out += [(w["map"], w["to"][0], w["to"][1]) for w in m["warps"]]
        out += [(m["id"], c[0], c[1]) for c in m["dynamic_warps"]]
    for mid, x, z in out:
        if not (0 <= x < len(maps[mid]["tiles"][0]) and 0 <= z < len(maps[mid]["tiles"])):
            raise ValueError(f"a warp or dynamic warp lands on {mid} at ({x}, {z}), outside the map")
    return out


FOOT_ON_WATER = ("seafoam_islands_b3f", "seafoam_islands_b4f")


def reachable(maps, entries):
    """(foot, reached): `foot` {map id: the set of cell indexes he can stand on FOOT, not on water, walking and surfing from `entries` [(map id, x, z)]},
    `reached` the ids of the maps he can come to at all (on foot or on water). The game's own rules:
    - a step needs the next cell's collision 0 and no elevation mismatch (IsElevationMismatchAt: a cell elevation of 0 or 15 never mismatches,
      else it must equal his); he arrives with the cell's own elevation, or 3 on a cell of 0 or 15, and keeps his elevation over a cell of 0 or 15
      (ObjectEventUpdateElevation), as src/water_rule.rs walks;
    - a side is shut by a MB_IMPASSABLE_* behaviour on the cell he leaves (that side) or the cell he enters (the side he comes in by);
    - a ledge cell (MB_JUMP_*) entered in its own direction is jumped on foot whatever the collision and the shut sides said: he lands two cells on;
    - SURF (src/surf.rs): from land at height 3 facing water whose height he cannot walk on (an elevation mismatch), not fast water (MB_FAST_WATER),
      he jumps onto it and is surfing; surfing he moves over water by the same step rules; walking at land of height 3 (collision 0) takes him off.
    Waterfalls are neither climbed nor descended, and a surfer's ledge is not modelled (simplifications of this walk: not claimed to change any foot set). A door or stair cell he is put on counts as stood on. Cells that are water are never in the result."""
    sides = {mid: (len(m["tiles"][0]), len(m["tiles"])) for mid, m in maps.items()}
    elev = lambda m, i: m["cells"][i] >> 12
    def settle(m, i, e):
        return elev(m, i) if elev(m, i) not in (0, 15) else e
    seen, todo = set(), []
    for mid, x, z in entries:
        i = z * sides[mid][0] + x
        st = (mid, i, settle(maps[mid], i, LAND), water(maps[mid], i) and settle(maps[mid], i, LAND) != LAND and mid not in FOOT_ON_WATER)
        if st not in seen:
            seen.add(st)
            todo.append(st)
    while todo:
        mid, i, e, surf = todo.pop()
        m = maps[mid]
        x, z = i % sides[mid][0], i // sides[mid][0]
        for d, (dx, dz) in SIDE.items():
            t = destination(maps, mid, x + dx, z + dz)
            if t is None:
                continue
            tid, tx, tz = t
            tm = maps[tid]
            n = tz * sides[tid][0] + tx
            if not surf and tm["behaviors"][n] == LEDGE[d]:
                # ShouldJumpLedge is asked after the collision, whatever it said (CheckForPlayerAvatarCollision): the ledge is jumped.
                t2 = destination(maps, tid, tx + dx, tz + dz)
                if t2 is None:
                    continue
                tid, tx, tz = t2
                tm = maps[tid]
                n = tz * sides[tid][0] + tx
                if (tm["cells"][n] >> 10) & 3:
                    continue  # a blocked landing cancels the jump
                nxt = (tid, n, settle(tm, n, e), False)
            else:
                if m["behaviors"][i] in BLOCKS[d] or tm["behaviors"][n] in BLOCKS[OPPOSITE[d]] or (tm["cells"][n] >> 10) & 3:
                    continue
                ne = elev(tm, n)
                cur = 0 if elev(m, i) == 0 else e  # src/lib.rs step_elevation: on a cell of 0 nothing mismatches
                mismatch = cur != 0 and ne not in (0, 15) and ne != cur
                if surf and not water(tm, n):
                    # He steps off onto land of height 3 (CanStopSurfing) or onto any land with no mismatch (a plain step); a waterfall is no land.
                    if tm["behaviors"][n] == MB_WATERFALL and tm["terrains"][n] & 2:
                        continue
                    if ne == LAND:
                        nxt = (tid, n, LAND, False)
                    elif not mismatch:
                        nxt = (tid, n, settle(tm, n, e), False)
                    else:
                        continue
                elif surf:
                    if mismatch:
                        continue
                    nxt = (tid, n, settle(tm, n, e), True)
                elif water(tm, n) and mismatch:
                    if cur != LAND or tm["behaviors"][n] == MB_FAST_WATER:
                        continue
                    nxt = (tid, n, ne, True)
                elif mismatch:
                    continue
                else:
                    se = settle(tm, n, e)
                    # src/surf.rs keep: walking onto water with no mismatch, he is surfing unless his height is 3 or the map is Seafoam B3F/B4F.
                    nxt = (tid, n, se, water(tm, n) and se != LAND and tid not in FOOT_ON_WATER)
            if nxt not in seen:
                seen.add(nxt)
                todo.append(nxt)
    out = {mid: set() for mid in maps}
    for mid, i, e, surf in seen:
        if not water(maps[mid], i):
            out[mid].add(i)
    return out, {mid for mid, _, _, _ in seen}


# The maps no walk reaches at all (no warp into them, no open connection edge, not by sea): he never stands in them, they are only seen. Named, so a
# second one is a stop with its name, not a quiet choice (FireRed's Saffron connection is the strip between Saffron's gates, seen from them).
VIEW_ONLY = ("saffron_connection",)


def stood_on(m, foot, reached):
    """The cell indexes to take map `m`'s ground from: those he stands on on foot (`foot`, from `reachable`). A map no walk reaches at all (`reached` False:
    no warp into it, no open connection edge, not by sea) is view-only: he never stands in it, so no cell is preferred and the ground is picked among all its dry
    collision-0 cells; only a map named in `VIEW_ONLY` may be view-only, any other stops with its name."""
    if foot:
        return foot
    if reached:
        raise ValueError(f"{m['id']} is reached only on water: no cell he stands on foot")
    if m["id"] not in VIEW_ONLY:
        raise ValueError(f"{m['id']}: no walk reaches it and it is not a named view-only map (ground_pick.VIEW_ONLY)")
    w = len(m["tiles"][0])
    return {i for i in range(len(m["cells"])) if dry(m, i % w, i // w)}


def counter(cells, behaviors, drawn, reach):
    """The metatile counts to take the ground from. `cells` are the map's cell words, `behaviors` each cell's behaviour, `drawn` which
    metatiles have anything drawn, `reach` the cell indexes the player can reach on foot. A metatile with nothing drawn (the Pokemon Tower's
    void) is never the ground, and a map whose floor cells all carry a behaviour (the Tower's) still gets the tile it walks on."""
    # A tie goes to the metatile that comes first in the map's cell order (Counter keeps first-seen order).
    tiers = (
        lambda i, v: i in reach and behaviors[i] == 0 and drawn[v & 1023],
        lambda i, v: i in reach and drawn[v & 1023],
    )
    for keep in tiers:
        c = collections.Counter(v & 1023 for i, v in enumerate(cells) if keep(i, v))
        if c:
            return c
    raise ValueError("no cell the player can reach on foot has a metatile with anything drawn")
