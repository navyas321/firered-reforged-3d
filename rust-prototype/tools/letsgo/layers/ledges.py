"""FireRed's ledges where Let's Go's ground has none (no FireRed thing is dropped, R15): each row is moved as the nearest anchored thing was
and laid where it cuts nobody off. A made ledge is a shut cell that answers as FireRed's (MB_JUMP_*), so it is laid as a `blocked` cell and
an `acts` row; the game jumps it its one way."""
import anchors

BEHAVIORS = {(1, 0): 0x38, (-1, 0): 0x39, (0, -1): 0x3A, (0, 1): 0x3B}
OWN = 3  # cells: a ledge of the zone's own this near is the same one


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


def lay(theirs, pairs, walked, own, entrance, things):
    """`theirs`: FireRed's {cell: way}; `pairs`: (FireRed's cell, the plan's) of what is anchored; `walked`, `own`: the zone's walked cells
    and ledges; `things`: the plan's cells that stay reached. -> ({cell: way} laid, rows refused)."""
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
        fits = there <= ground and not there & (set(things) | {entrance}) and all(
            (x - way[0], y - way[1]) in ground - there and (x + way[0], y + way[1]) in ground - there for x, y in there)
        if fits:
            was = anchors.distances(ground, entrance, ledged)
            ledged.update({c: way for c in there})
            now = anchors.distances(ground - there, entrance, ledged)
            # nothing reached before is lost, and from each of those one still gets back to where one came in
            fits = all(anchors._met(now, c) < anchors.FAR and anchors._met(anchors.distances(ground - there, c, ledged), entrance) < anchors.FAR
                       for c in things if anchors._met(was, c) < anchors.FAR)
        if fits:
            laid.update({c: way for c in there})
        else:
            refused += 1
    return laid, refused
