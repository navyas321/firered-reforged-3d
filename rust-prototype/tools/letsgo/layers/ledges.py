"""FireRed's ledges where Let's Go's ground has none (no FireRed thing is dropped, R15): each row is moved as the nearest anchored thing was
and laid where it cuts nobody off. A made ledge is a shut cell that answers as FireRed's (MB_JUMP_*), so it is laid as a `blocked` cell and
an `acts` row; the game jumps it its one way."""
import anchors

BEHAVIORS = {(1, 0): 0x38, (-1, 0): 0x39, (0, -1): 0x3A, (0, 1): 0x3B}
OWN = 3  # cells: a ledge of the zone's own this near is the same one
REACH = 16  # cells: how far a row is looked for ground
SHIFTS = sorted(((x, y) for x in range(-REACH, REACH + 1) for y in range(-REACH, REACH + 1) if abs(x) + abs(y) <= REACH), key=lambda s: (abs(s[0]) + abs(s[1]), s))


def rows(theirs):
    """The ledge cells that lie side by side and are jumped the same way."""
    left, out = dict(theirs), []
    while left:
        first = min(left)
        way = left.pop(first)
        row = [first]
        for x, y in row:
            for c in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if left.get(c) == way:
                    del left[c]
                    row.append(c)
        out.append((row, way))
    return out


def ways_in(zone, walked):
    """The zone's cells one comes in by: its own doors' (never their `arrive`, a cell of the other zone) and the walked edge of each join."""
    sides = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    out = {tuple(c) for d in zone.get("doors", []) for c in d["cells"]}
    for join in zone.get("joins", []):
        dx, dz = sides[join["side"]]
        far = max((x * dx + z * dz for x, z in walked), default=None)
        out |= {c for c in walked if c[0] * dx + c[1] * dz == far}
    return sorted(out)


def doorsteps(zone):
    """The cell before each cell of a door walked into one way (`dir`): nothing is stood or laid there, or the door never opens."""
    steps = {"north": (0, -1), "south": (0, 1), "west": (-1, 0), "east": (1, 0)}
    return {(x - steps[d["dir"]][0], z - steps[d["dir"]][1]) for d in zone.get("doors", []) if d.get("dir") in steps for x, z in d["cells"]}


def _back(ledges):
    """The same ground walked backwards: each ledge jumped the other way."""
    out = anchors.Ledges({c: (-w[0], -w[1]) for c, w in ledges.items()})
    out.walls, out.movers = ledges.walls, ledges.movers
    return out


def _shuts_nothing(ground, cells, ledged, trial, entrances):
    """From every way in, what was walked to still is, and what led back to it still does."""
    seen = set()
    for e in entrances:
        if e in seen:
            continue
        for was, now in ((ledged, trial), (_back(ledged), _back(trial))):
            before = set(anchors.distances(ground, e, was))
            if before - cells - set(anchors.distances(ground - cells, e, now)):
                return False
            if was is ledged:
                seen |= before
    return True


def lay(theirs, pairs, walked, own, entrance, things, ways=()):
    """`theirs`: FireRed's {cell: way}; `pairs`: (FireRed's cell, the plan's) of what is anchored; `walked`, `own`: the zone's walked cells
    and ledges; `things`: the plan's cells no ledge lies on; `ways`: the zone's other ways in. No ground reached is shut. -> ({cell: way} laid, rows refused)."""
    laid, refused = {}, 0
    for row, way in rows(theirs) if pairs else []:
        fr, to = min(pairs, key=lambda p: (min(abs(p[0][0] - x) + abs(p[0][1] - y) for x, y in row), p))
        there = {(x + to[0] - fr[0], y + to[1] - fr[1]) for x, y in row}
        if any(abs(a - x) + abs(b - y) <= OWN for a, b in own for x, y in there):
            continue
        ledged = anchors.Ledges(own)
        ledged.update(laid)
        ledged.walls, ledged.movers = getattr(own, "walls", set()), getattr(own, "movers", {})
        ground = walked - set(laid)
        taken = set(things) | {entrance}
        taken |= {(x + dx, y + dy) for x, y in things if (x, y) not in ground for dx, dy in anchors.STEPS}  # what is on a shut cell is met from beside it
        found = []
        for dx, dy in SHIFTS:  # where it lay, else the nearest ground that takes the most of it
            cells = {(x + dx, y + dy) for x, y in there}
            cells = {(x, y) for x, y in cells if (x, y) in ground - taken and (x - way[0], y - way[1]) in ground - cells and (x + way[0], y + way[1]) in ground - cells}
            if cells and not any(abs(a - x) + abs(b - y) <= OWN for a, b in own for x, y in cells):
                found.append(cells)
        for cells in sorted(found, key=len, reverse=True)[:40]:  # (stable: of as many, the nearest)
            trial = anchors.Ledges(ledged)
            trial.walls, trial.movers = ledged.walls, ledged.movers
            trial.update({c: way for c in cells})
            if _shuts_nothing(ground, cells, ledged, trial, [entrance] + list(ways)):
                laid.update({c: way for c in cells})
                break
        else:
            refused += 1
    return laid, refused
