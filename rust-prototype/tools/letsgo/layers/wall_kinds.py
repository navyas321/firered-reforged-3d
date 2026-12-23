"""What FireRed draws on each blocked cell of a place Let's Go lacks, for the maker (the zone's `walls`, world/FORM.md), from FireRed's own lists
of its metatiles by kind (world.json): 't' tree, 'b' round bush or hedge, 'f' fence, 's' sign, 'r' stone (rock, cliff, wall), 'w' in none of
these and beside water (the rocky shore), '?' in none."""

LISTS = (('t', 'tree_metatiles'), ('b', 'bush_metatiles'), ('f', 'fence_metatiles'), ('s', 'sign_metatiles'), ('r', 'stone_metatiles'))
METATILE = 0x3FF      # of a cell's word; the rest is collision and elevation


def of(place, cells):
    """Rows of letters like the zone's `cells`, ' ' where the cell is not blocked."""
    width, out = len(cells[0]), []
    for y, row in enumerate(cells):
        line = ''
        for x, c in enumerate(row):
            if c != '#':
                line += ' '
                continue
            mid = place['cells'][y * width + x] & METATILE
            kind = next((k for k, key in LISTS if mid in (place.get(key) or ())), None)
            wet = any(0 <= y + b < len(cells) and 0 <= x + a < width and cells[y + b][x + a] == '~' for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            line += kind or ('w' if wet else '?')
        out.append(line)
    return out
