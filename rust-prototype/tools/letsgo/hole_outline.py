"""sevii-lawn-holes: the one outline of a water hole in a made Sevii lawn.

A water hole is cut out of the lawn by the square of each of its cells, so its corners are square and sharp: the lawn's lid, the bank face under it and the bed
below do not meet the same way there (a notch, a gap showing the sky between them). The rule, one outline for all three:

 1. A water cell whose two sides on one corner both have land beside them, and the land beyond that corner too, has that corner EASED: cut across, EASE tiles
    along each of the two sides, a diagonal between the cut points.
 2. The lid (the lawn's floor) takes the triangle the cut leaves over the cell's corner; the bank face stands on the diagonal and ends EASE short of the corner
    on each side; the bed (the flat floor of the hole) is the cell's square without that triangle: all three have the cut points as their ends.
 3. No gap: every cut point is the end of the lid's triangle, of two bank faces (the side's and the diagonal's) and a corner of the bed's outline.
"""

EASE = 0.5       # tiles: how far along each side of the cell the cut starts from the corner

# the corners of a cell as (sx, sz), in the order the bed's quad lists them (write_walk)
CORNERS = ((-1, -1), (1, -1), (1, 1), (-1, 1))


def is_land(tiles, x, z):
    """A cell of the map that is neither water nor blocked."""
    return 0 <= z < len(tiles) and 0 <= x < len(tiles[0]) and tiles[z][x] not in ('X', 'W')


def is_solid(tiles, x, z):
    """A cell of the map that is not water: land or rock (a blocked cell)."""
    return 0 <= z < len(tiles) and 0 <= x < len(tiles[0]) and tiles[z][x] != 'W'


def eased_corners(tiles, cells):
    """{cell: [(sx, sz), ...]} for each water cell of `cells` with an eased corner (the order of CORNERS): both sides of the corner and the cell beyond it are no water,
    and at least one side is land (the lid's triangle takes its ground); the other may be rock, whose own face stands as it is: the cut's volume is closed by the lid, the
    diagonal face and the rock's face."""
    out = {}
    for (cx, cz) in sorted(cells):
        if not (0 <= cz < len(tiles) and 0 <= cx < len(tiles[0])) or tiles[cz][cx] != 'W':
            continue
        got = [(sx, sz) for sx, sz in CORNERS
               if is_solid(tiles, cx + sx, cz) and is_solid(tiles, cx, cz + sz) and is_solid(tiles, cx + sx, cz + sz)
               and (is_land(tiles, cx + sx, cz) or is_land(tiles, cx, cz + sz))]
        if got:
            out[(cx, cz)] = got
    return out


def cut_points(cell, corner, ease=EASE):
    """(k, p, q): the cell's corner `k`, the cut point `p` on the side toward the land of (0, sz) and `q` on the side toward the land of (sx, 0); all (x, z)."""
    (cx, cz), (sx, sz) = cell, corner
    k = (cx + sx * 0.5, cz + sz * 0.5)
    return k, (k[0] - sx * ease, k[1]), (k[0], k[1] - sz * ease)


def cell_outline(cell, corners=(), ease=EASE):
    """The cell's outline as [(x, z)] in the order of CORNERS: the square's four corners, an eased corner as its two cut points (in the order round the cell)."""
    cx, cz = cell
    out = []
    for sx, sz in CORNERS:
        if (sx, sz) not in corners:
            out.append((cx + sx * 0.5, cz + sz * 0.5))
            continue
        _, p, q = cut_points(cell, (sx, sz), ease)
        # walking round the cell, the cut point on the side we arrive along comes first: arriving from a corner that differs in x we walk the line z = const, where p lies
        prev = CORNERS[(CORNERS.index((sx, sz)) - 1) % 4]
        first, second = (p, q) if (prev[0] != sx) else (q, p)
        out += [first, second]
    return out


def eased_end(end, middle, cell, corners, ease=EASE):
    """The end of a side of `cell` (its point `end`, the side's middle `middle`): moved EASE along the side toward the middle when it is an eased corner of `corners`."""
    (cx, cz) = cell
    corner = (1 if end[0] > cx else -1, 1 if end[1] > cz else -1)
    if corner not in corners:
        return end
    dx, dz = middle[0] - end[0], middle[1] - end[1]
    n = (dx * dx + dz * dz) ** 0.5 or 1.0
    return (end[0] + dx / n * ease, end[1] + dz / n * ease)
