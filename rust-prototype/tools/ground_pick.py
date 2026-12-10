"""Which metatile is a map's source-art ground (import_art): the one the player mostly walks on that has a picture.

The player walks only where he can get on foot from the map's own entry cells, by the game's own rules: a cell is
reachable when its collision bits are 0 and the elevations agree (src/event_object_movement.c IsElevationMismatchAt,
ObjectEventUpdateElevation). A walkable-looking cell no entry reaches (the S.S. Anne corridor's black surround) is never counted."""
import collections

SIDE = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}
OPPOSITE = {"up": "down", "down": "up", "left": "right", "right": "left"}
# include/constants/metatile_behaviors.h: MB_IMPASSABLE_* (0x30-0x37) block the sides they name (metatile_behavior.c MetatileBehavior_Is*Blocked),
# MB_JUMP_EAST/WEST/NORTH/SOUTH (0x38-0x3B) are the ledges.
BLOCKS = {"right": (0x30, 0x34, 0x36), "left": (0x31, 0x35, 0x37), "up": (0x32, 0x34, 0x35), "down": (0x33, 0x36, 0x37)}
LEDGE = {"right": 0x38, "left": 0x39, "up": 0x3A, "down": 0x3B}


def entry_cells(width, height, spawn, warps, dynamic_warps, connections, sizes):
    """The map's own entry cells (x, z): where the player is put on it by a new game (spawn), a warp (each warp's own cell and each
    dynamic warp's) or a connection: the cells of the edge the connection is on that the neighbour's own edge meets, the neighbour's cell
    c lying at ours c + offset along the edge (`sizes`: {map id: (width, height)} of the world's maps; a neighbour not in it is a KeyError)."""
    out = []
    if spawn:
        out.append(tuple(spawn))
    out += [tuple(w["at"]) for w in warps]
    out += [tuple(c) for c in dynamic_warps]
    for c in connections:
        dx, dz = SIDE[c["direction"]]
        nw, nh = sizes[c["map"]]
        if dz:
            out += [(x, 0 if dz < 0 else height - 1) for x in range(width) if 0 <= x - c["offset"] < nw]
        else:
            out += [(0 if dx < 0 else width - 1, z) for z in range(height) if 0 <= z - c["offset"] < nh]
    return out


def reachable(cells, behaviors, width, entries):
    """The set of cell indexes a player on foot can stand on, starting from `entries` (x, z). `cells` are the map's cell words (metatile in
    the low 10 bits, collision in bits 10-11, elevation in bits 12-15), `behaviors` each cell's metatile behaviour. The game's own rules
    (src/field_player_avatar.c CheckForPlayerAvatarCollision, src/event_object_movement.c):
    - a step needs the next cell's collision 0 and no elevation mismatch (IsElevationMismatchAt: the player's elevation 0 never mismatches,
      a cell elevation of 0 or 15 never does, else they must be equal); after a step the player takes the cell's elevation unless the cell he
      left or enters is 15 (ObjectEventUpdateElevation); he arrives with elevation 0, so on a 15 cell he has 0;
    - a side is shut by a MB_IMPASSABLE_* behaviour on the cell he leaves (that side) or the cell he enters (the side he comes in by) (IsMetatileDirectionallyImpassable);
    - a ledge cell (MB_JUMP_*) entered in its own direction is jumped whatever the collision and the shut sides said: he lands two cells on (ShouldJumpLedge, GetLedgeJumpDirection).
    The player is put on an entry cell whatever it holds (the game checks only the cell he steps to). Raises ValueError when no entry is on the map."""
    height = len(cells) // width
    elev = lambda i: cells[i] >> 12
    start = lambda i: 0 if elev(i) == 15 else elev(i)
    seen, todo = set(), []
    for x, z in entries:
        i = z * width + x
        if 0 <= x < width and 0 <= z < height and (i, start(i)) not in seen:
            seen.add((i, start(i)))
            todo.append((i, start(i)))
    if not todo:
        raise ValueError("no entry cell of the map is on the map")
    def settle(i, e, n):
        """His elevation after a move from cell i to n."""
        return e if elev(i) == 15 or elev(n) == 15 else elev(n)
    while todo:
        i, e = todo.pop()
        x, z = i % width, i // width
        for d, (dx, dz) in SIDE.items():
            nx, nz = x + dx, z + dz
            if not (0 <= nx < width and 0 <= nz < height):
                continue
            n = nz * width + nx
            if behaviors[n] == LEDGE[d]:
                # ShouldJumpLedge is asked after the collision, whatever it said (CheckForPlayerAvatarCollision): the ledge is jumped.
                lx, lz = nx + dx, nz + dz
                if not (0 <= lx < width and 0 <= lz < height):
                    continue
                n = lz * width + lx
                e2 = settle(i, e, n)
            else:
                if behaviors[i] in BLOCKS[d] or behaviors[n] in BLOCKS[OPPOSITE[d]] or (cells[n] >> 10) & 3:
                    continue
                ne = elev(n)
                if e != 0 and ne not in (0, 15) and ne != e:
                    continue
                e2 = settle(i, e, n)
            if (n, e2) not in seen:
                seen.add((n, e2))
                todo.append((n, e2))
    return {i for i, _ in seen}


def counter(cells, behaviors, drawn, reach):
    """The metatile counts to take the ground from. `cells` are the map's cell words, `behaviors` each cell's behaviour, `drawn` which
    metatiles have anything drawn, `reach` the cell indexes the player can reach on foot. A metatile with nothing drawn (the Pokemon Tower's
    void) is never the ground, and a map whose floor cells all carry a behaviour (the Tower's) still gets the tile it walks on."""
    tiers = (
        lambda i, v: i in reach and behaviors[i] == 0 and drawn[v & 1023],
        lambda i, v: i in reach and drawn[v & 1023],
    )
    for keep in tiers:
        c = collections.Counter(v & 1023 for i, v in enumerate(cells) if keep(i, v))
        if c:
            return c
    raise ValueError("no cell the player can reach on foot has a metatile with anything drawn")
