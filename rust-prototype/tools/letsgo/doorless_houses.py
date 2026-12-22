"""doorless-houses: FireRed draws some houses without a door (Saffron's rows south of the Gym). The import finds a building by its entry, so those blocks got rock mounds
and small trees. Here their blocks are found by rule, from the ends of the roof row and the front row of the map's own houses with a door. Each takes a house of the town at a made door at its front."""

TALL = 6          # rows: the tallest building read
WIDTHS = (3, 4, 5, 6)      # cells a house or block is wide, the narrowest first
TOWNS = ('MAP_TYPE_TOWN', 'MAP_TYPE_CITY')      # only a town has a house with no door; a route's blocks of these shapes are cliffs and huts
NATURE = ('tree_metatiles', 'bush_metatiles', 'fence_metatiles', 'door_metatiles')      # not the stone list: it holds Saffron's roof (669), why its houses wore mounds


def _meta(fm, x, z):
    return fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff


def _solid(fm, x, z, skip):
    return 0 <= z < len(fm['tiles']) and 0 <= x < len(fm['tiles'][0]) and fm['tiles'][z][x] == 'X' and _meta(fm, x, z) not in skip


def _skip(fm):
    return {m for k in NATURE for m in (fm.get(k) or [])}


def edges(fm, entries):
    """What FireRed draws the two ends of a house's roof row and of its front row with, read from the map's own houses with a door (FireRed's town house is four cells
    wide and four rows high with its door in the second column): ({(left, right) of a roof row}, {(left, right) of a front row})."""
    w = len(fm['tiles'][0])
    roofs, fronts = set(), set()
    for e in entries:
        if e['kind'] != 'house':
            continue
        x, z = e['cells'][0]
        if x - 1 < 0 or x + 2 >= w or z - 3 < 0:
            continue
        for row, out in ((z - 3, roofs), (z, fronts)):
            if all(fm['tiles'][row][i] == 'X' for i in (x - 1, x + 2)):
                pair = (_meta(fm, x - 1, row), _meta(fm, x + 2, row))
                if pair[0] != pair[1]:
                    out.add(pair)
    return roofs, fronts


def wide_ends(fm, entries):
    """FireRed's wide house (Cerulean: six cells, its door the third; drawn five or six wide without a door): the two ends of its roof row and of its front row,
    read where two or more of the map's own door houses have the same ends there: ({roof pairs}, {front pairs})."""
    w = len(fm['tiles'][0])
    out = []
    for row in (-3, 0):
        seen = {}
        for e in entries:
            x, z = e['cells'][0]
            if e['kind'] != 'house' or x - 2 < 0 or x + 3 >= w or z + row < 0:
                continue
            if all(fm['tiles'][z + row][i] == 'X' for i in (x - 2, x + 3)):
                pair = (_meta(fm, x - 2, z + row), _meta(fm, x + 3, z + row))
                if pair[0] != pair[1]:
                    seen[pair] = seen.get(pair, 0) + 1
        out.append({pair for pair, n in seen.items() if n >= 2})
    return tuple(out)


def _runs(fm, pairs, z, skip, wide=()):
    """The stretches (x0, x1) of row z that run from a left end to its right end with solid cells between, the narrowest first."""
    out, x = [], 0
    while x < len(fm['tiles'][0]):
        got = None
        if _solid(fm, x, z, skip):
            # a wide house's ends first: its first cells can also be a narrow house's two ends
            for n, ends in [(n, wide) for n in (6, 5)] + [(n, pairs) for n in WIDTHS]:
                if all(_solid(fm, x + i, z, skip) for i in range(n)) and (_meta(fm, x, z), _meta(fm, x + n - 1, z)) in ends:
                    got = n
                    break
        if got:
            out.append((x, x + got - 1))
            x += got
        else:
            x += 1
    return out


def blocks(fm, entries, taken=()):
    """The doorless houses of `fm`: [(x0, x1, z0, z1)] (cells, both ends in). A house is a solid block under a roof row, or over a front row, that the map's own door
    houses are drawn with, holds no way in and is not `taken` (the cells the placed buildings stand on) for more than a quarter."""
    if fm.get('indoor') or fm.get('map_type') not in TOWNS:
        return []
    skip = _skip(fm)
    roofs, fronts = edges(fm, entries)
    wide_roofs, wide_fronts = wide_ends(fm, entries)
    ways = {tuple(c) for e in entries for c in e['cells']}
    taken = set(map(tuple, taken))
    out, held = [], set()
    for pairs, wide, step in ((roofs, wide_roofs, 1), (fronts, wide_fronts, -1)):
        for z in range(len(fm['tiles'])):
            for x0, x1 in _runs(fm, pairs, z, skip, wide):
                rows = [z]
                while len(rows) < TALL:
                    nz = rows[-1] + step
                    # every cell blocked and not a whole row of hedge or fence (Saffron's shop fronts hold metatiles FireRed also lists as fence)
                    if not (all(0 <= nz < len(fm['tiles']) and fm['tiles'][nz][x] == 'X' for x in range(x0, x1 + 1)) and any(_solid(fm, x, nz, skip) for x in range(x0, x1 + 1))):
                        break
                    ends = (_meta(fm, x0, nz), _meta(fm, x1, nz))
                    if ends in pairs:
                        break      # the next house's own end row
                    rows.append(nz)
                    if ends in (fronts if step > 0 else roofs):
                        break
                cells = {(x, r) for x in range(x0, x1 + 1) for r in rows}
                below = {(x, max(rows) + 1) for x in range(x0, x1 + 1)}      # a way in right under a block: it is that building's upper part (Saffron's Dojo)
                # a wide block's way in two rows down, under a blocked cell, is its building's door too (Fuchsia (24,5): the Safari entrance's upper rows)
                if x1 - x0 >= 4 and any(fm['tiles'][r - 1][x] == 'X' and (x, r) in ways for x, r in ((x, max(rows) + 2) for x in range(x0, x1 + 1))):
                    continue
                if len(rows) < 3 or (cells | below) & ways or cells & held or len(cells & taken) * 4 > len(cells):
                    continue
                held |= cells
                if step > 0 and len(rows) == 4:
                    fronts.add((_meta(fm, x0, max(rows)), _meta(fm, x1, max(rows))))      # a whole house's wall with no door in it: a front too
                out.append((x0, x1, min(rows), max(rows)))
    return sorted(out, key=lambda b: (b[2], b[0]))


def entry_of(box):
    """The made door of a doorless house: in its front row, its second cell from the left (where FireRed's town house has its door)."""
    x0, x1, z0, z1 = box
    x = min(x0 + 1, x1)
    return dict(cells=[(x, z1)], at=(float(x), float(z1)), map=None, kind='house', arrow=None, doorless=box)


def source(entry, entries, own_doors, row_copy):
    """The house a doorless one is a copy of: the town's row house nearest to it (`row_copy`, the importer's), else its nearest house with a building of its own; None when the town has none."""
    got = row_copy(entry, entries, own_doors)
    if got is not None:
        return got
    near = sorted((abs(a[0] - entry['at'][0]) + abs(a[1] - entry['at'][1]), a) for a in (tuple(o['at']) for o in entries if o['kind'] == 'house') if a in own_doors)
    return own_doors[near[0][1]] if near else None


def build(mid, fm, entries, taken, place_one, log=print):
    """The step over one map: each doorless house is handed to `place_one(its made entry)`, which places a building there and says whether it did. Returns the cells of the
    houses that stand: no mound, rock or tree goes on them. A block no house of the town fits keeps the fill it had (bare ground would be worse), and the log says so."""
    cells = set()
    for box in blocks(fm, entries, taken):
        x0, x1, z0, z1 = box
        stands = place_one(entry_of(box))
        log('%s: doorless house at x %d..%d z %d..%d (FireRed draws it with no door): %s' % (mid, x0, x1, z0, z1, 'a house stands' if stands else 'NO HOUSE FITS, the fill stays'))
        if stands:
            cells |= {(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
    return cells
