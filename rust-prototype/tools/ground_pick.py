"""Which metatile is a map's source-art ground (import_art): the one the player mostly walks on that has a picture.

The player walks only where he can get on foot from the map's own entry cells, by the game's own rules: a cell is
reachable when its collision bits are 0 and the elevations agree (src/event_object_movement.c IsElevationMismatchAt,
ObjectEventUpdateElevation). A walkable-looking cell no entry reaches (the S.S. Anne corridor's black surround) is never counted."""
import collections

SIDE = {"up": (0, -1), "down": (0, 1), "left": (-1, 0), "right": (1, 0)}


def entry_cells(width, height, spawn, warps, dynamic_warps, connections):
    """The map's own entry cells (x, z): where the player is put on it by a new game (spawn), a warp (each warp's own cell and each
    dynamic warp's) or a connection (the cells of the edge the connection is on)."""
    out = []
    if spawn:
        out.append(tuple(spawn))
    out += [tuple(w["at"]) for w in warps if "at" in w]
    out += [tuple(w["at"]) for w in dynamic_warps if "at" in w]
    for c in connections:
        dx, dz = SIDE[c["direction"]]
        edge = [(x, 0 if dz < 0 else height - 1) for x in range(width)] if dz else [(0 if dx < 0 else width - 1, z) for z in range(height)]
        out += edge
    return out


def reachable(cells, width, entries):
    """The set of cell indexes a player on foot can stand on, starting from `entries` (x, z). `cells` are the map's cell words (metatile in
    the low 10 bits, collision in bits 10-11, elevation in bits 12-15). A step to a neighbour needs its collision 0 and no elevation
    mismatch: the player's elevation 0 never mismatches, a cell elevation 0 or 15 never does, else the two must be equal; after a step
    the player takes the cell's elevation unless the cell he left or the one he enters is 15 (ObjectEventUpdateElevation).
    An entry cell with collision bits is no place to stand and starts nothing. Raises ValueError when no entry is a cell one can stand on."""
    height = len(cells) // width
    elev = lambda i: cells[i] >> 12
    seen, todo = set(), []
    for x, z in entries:
        i = z * width + x
        if 0 <= x < width and 0 <= z < height and not (cells[i] >> 10) & 3 and (i, elev(i)) not in seen:
            seen.add((i, elev(i)))
            todo.append((i, elev(i)))
    if not todo:
        raise ValueError("no entry cell of the map is a cell the player can stand on")
    while todo:
        i, e = todo.pop()
        x, z = i % width, i // width
        for dx, dz in SIDE.values():
            nx, nz = x + dx, z + dz
            if not (0 <= nx < width and 0 <= nz < height):
                continue
            n = nz * width + nx
            if (cells[n] >> 10) & 3:
                continue
            ne = elev(n)
            if e != 0 and ne not in (0, 15) and ne != e:
                continue
            state = (n, e if elev(i) == 15 or ne == 15 else ne)
            if state not in seen:
                seen.add(state)
                todo.append(state)
    return {i for i, _ in seen}


def counter(cells, behaviors, drawn, reach):
    """The metatile counts to take the ground from. `cells` are the map's cell words, `behaviors` each cell's behaviour, `drawn` which
    metatiles have anything drawn, `reach` the cell indexes the player can reach on foot. A metatile with nothing drawn (the Pokemon Tower's
    void) is never the ground, and a map whose floor cells all carry a behaviour (the Tower's) still gets the tile it walks on."""
    tiers = (
        lambda i, v: i in reach and behaviors[i] == 0 and drawn[v & 1023],
        lambda i, v: i in reach and drawn[v & 1023],
        lambda i, v: drawn[v & 1023],
        lambda i, v: True,
    )
    for keep in tiers:
        c = collections.Counter(v & 1023 for i, v in enumerate(cells) if keep(i, v))
        if c:
            return c
    return collections.Counter()
