"""What FireRed draws on each blocked cell of a place Let's Go lacks, for the maker (the zone's `walls`, world/FORM.md), from FireRed's own lists
of its metatiles by kind (world.json): 't' tree, 'b' round bush or hedge, 'f' fence, 's' sign, 'r' stone (rock, cliff, wall), 'h' a building's
front, 'm' 'o' 'n' 'i' a market stall's crates, pots, flower tub and poles, 'w' a rock in water, or in none of these and beside it (the rocky shore), 'g' sand a path ends in, '?' in none."""

LISTS = (('t', 'tree_metatiles'), ('b', 'bush_metatiles'), ('f', 'fence_metatiles'), ('s', 'sign_metatiles'), ('r', 'stone_metatiles'))
METATILE = 0x3FF      # of a cell's word; the rest is collision and elevation
# a Center's and a Mart's own tiles, four wide: a building's, though FireRed's list of stone holds some of them (BUG-5e1a7c73)
BUILDING = {('primary/general', row + i) for row in (0x30, 0x38, 0x40, 0x48) for i in range(4)}
# in no list, told by what the tile does: a signpost, a warp's door (a building's front, 'h'), a rock in water
BEHAVES = {0x84: 's', 0x69: 'h', 0x10: 'w', 0x11: 'w', 0x12: 'w', 0x15: 'w'}
# in no list and doing nothing: looked at in FireRed's own tiles, by the second tileset and the number
LOOKED_AT = {('secondary/fuchsia_city', 0x304): 'b', ('secondary/sevii_islands_123', 0x2f1): 'h',
             # the Sevii houses' walls, windows and roofs; a ruin's stonework; a sand path's grassy edge ('g': ground alone)
             **{('secondary/sevii_islands_123', m): 'h' for m in (0x28e, 0x296, 0x29e, 0x2ad, 0x2ae, 0x2af)},
             ('secondary/sevii_islands_67', 0x2e9): 'h', ('secondary/sevii_islands_67', 0x2d9): 'r', ('primary/general', 0xdb): 'g', ('primary/general', 0xdd): 'g',
             # a Center's front wall; a harbour's roof; small and great trees; a boulder ('w': low rocks); a ruin's stone front
             **{('primary/general', m): 'h' for m in (0x60, 0x61, 0x186)}, ('secondary/sevii_islands_45', 0x2cc): 'h',
             ('primary/general', 0x23): 't', ('secondary/fuchsia_city', 0x30b): 't', ('secondary/sevii_islands_45', 0x309): 'w',
             ('secondary/sevii_islands_67', 0x2e0): 'r',
             # Tanoby's temple roof and front: in no list they were no rock, and the mound had a hole in its middle (BUG-5e1a7bc5)
             **{('secondary/sevii_islands_67', m): 'r' for m in (0x2c8, 0x2c9, 0x2ca, 0x2d0, 0x2d1, 0x2d2, 0x2d8, 0x2da)}, ('secondary/sevii_islands_67', 0x2e2): 'r',
             # the Sevii houses' walls and roofs; a Center's and a rest house's wall; a path's sand; a rock edge
             **{('secondary/sevii_islands_45', m): 'h' for m in (0x289, 0x299, 0x29b, 0x29c, 0x29d)},
             **{('secondary/sevii_islands_123', m): 'h' for m in (0x286, 0x287, 0x29f)}, **{('secondary/sevii_islands_67', m): 'h' for m in (0x289, 0x299)},
             ('primary/general', 0x19f): 'h', ('secondary/fuchsia_city', 0x2cd): 'h', ('primary/general', 0xd4): 'g', ('primary/general', 0x207): 'r',
             # a Center's and a Mart's roofs and walls; the other Sevii houses; a path's sand; a fence post
             **{('primary/general', m): 'h' for m in (0x33, 0x41, 0x48, 0x49, 0x4a, 0x63)},
             **{('secondary/sevii_islands_67', m): 'h' for m in (0x28a, 0x28b, 0x28c, 0x28d, 0x291, 0x295, 0x29b, 0x29c)},
             ('primary/general', 0xdc): 'g', ('primary/general', 0xf8): 'f',
             # more roofs and walls (Center, Mart, rest house, Sevii houses, a stall's awning); path sand; fence posts; cliff corners; trees
             **{('primary/general', m): 'h' for m in (0x4b, 0x30, 0x31, 0x58, 0x187, 0x50, 0x197)},
             **{('secondary/sevii_islands_45', m): 'h' for m in (0x2f1, 0x2fe, 0x28a, 0x28d, 0x295, 0x2e2, 0x291)},
             **{('secondary/sevii_islands_123', m): 'h' for m in (0x2a7, 0x28f, 0x2a6, 0x2a5, 0x2a9)},
             **{('secondary/sevii_islands_67', m): 'h' for m in (0x29d,)},
             **{('secondary/fuchsia_city', m): 'h' for m in (0x2c4, 0x2c6, 0x2cc, 0x2ce)},
             **{('primary/general', m): 'g' for m in (0xe4, 0x1e6)},
             ('secondary/sevii_islands_123', 0x385): 'g',      # Mt. Ember's plain sand past its flight
             **{('primary/general', m): 'f' for m in (0xe8, 0xeb)},
             **{('secondary/sevii_islands_123', m): 'f' for m in (0x327,)},
             **{('secondary/sevii_islands_67', m): 'r' for m in (0x31d, 0x31f)},
             **{('secondary/sevii_islands_45', m): 'r' for m in (0x307, 0x281)},
             **{('primary/general', m): 't' for m in (0x1b,)},
             **{('secondary/sevii_islands_67', m): 't' for m in (0x35b, 0x35d, 0x363, 0x364, 0x365)},
             **{('secondary/sevii_islands_123', m): 't' for m in (0x340, 0x343)},
             # shut cells no list named, drawn as bare lawn: tree crowns, fence posts, a stall's crate
             **{('secondary/fuchsia_city', m): 't' for m in (0x325, 0x31d)}, **{('secondary/sevii_islands_67', m): 't' for m in (0x300, 0x301, 0x302, 0x303, 0x30b, 0x35c, 0x360, 0x361, 0x362)},
             **{('secondary/sevii_islands_123', m): 't' for m in (0x330, 0x331, 0x332, 0x333, 0x33b)}, **{('secondary/sevii_islands_123', m): 'f' for m in (0x324, 0x32c)},
             ('secondary/sevii_islands_45', 0x2bf): 'f', ('secondary/sevii_islands_123', 0x2a1): 'm',
             # a market's awning, a shop with a blue roof, the pillar at Memorial Pillar, Trainer Tower's foot, a ruin's door, more Sevii houses
             **{('secondary/fuchsia_city', m): 'h' for m in (0x2c7, 0x2d1, 0x2d3, 0x2d7)},
             **{('secondary/sevii_islands_67', m): 'h' for m in (0x34b, 0x31b, 0x2c3)},
             **{('primary/general', m): 'h' for m in (0x3b, 0x18f)},
             **{('secondary/sevii_islands_67', m): 'r' for m in (0x2bf, 0x2c6, 0x2cb, 0x2cd, 0x315, 0x33c, 0x33e, 0x32e, 0x367)},
             **{('primary/general', m): 'r' for m in (0x133,)},
             **{('secondary/sevii_islands_123', m): 'h' for m in (0x31f, 0x383, 0x38b, 0x2b0, 0x2b2, 0x283, 0x284, 0x285, 0x289, 0x28a, 0x28d, 0x295, 0x299, 0x29a, 0x29d, 0x2e9, 0x2ea, 0x2ed)},
             **{('secondary/sevii_islands_123', m): 'f' for m in (0x32a,)},
             **{('secondary/sevii_islands_123', m): 't' for m in (0x311,)},
             **{('secondary/sevii_islands_45', m): 'h' for m in (0x284, 0x30b, 0x2c3, 0x2a8, 0x2a9, 0x2aa, 0x2ab, 0x2b0, 0x2b3, 0x2b8, 0x2ba, 0x2bb, 0x2f0, 0x2f2, 0x28b, 0x28c, 0x2fd, 0x2ff, 0x310, 0x313, 0x30d, 0x30e, 0x30f)},
             **{('secondary/sevii_islands_45', m): 'r' for m in (0x2c8, 0x2c9, 0x2d0, 0x2d1, 0x2d8, 0x2d9)},
             **{('secondary/sevii_islands_45', m): 'w' for m in (0x30a,)},
             **{('secondary/sevii_islands_67', m): 't' for m in (0x310, 0x313)},
             # a market stall's goods, each by what its tile draws: crates 'm', pots 'o', a flower tub 'n', the poles of its awning 'i'
             **{('secondary/sevii_islands_123', m): 'm' for m in (0x2a0, 0x2ab, 0x2b3)}, **{('secondary/sevii_islands_123', m): 'o' for m in (0x2b9, 0x2bc)},
             ('secondary/sevii_islands_123', 0x2bb): 'n', **{('secondary/sevii_islands_123', m): 'i' for m in (0x2b8, 0x2ba)}}


# FireRed's path tiles by tileset (secondary numbers from 0), looked at in FireRed's own pictures on the walked ground of the open-air places
# Let's Go lacks: sand (whole, its edges and corners over grass) and dirt. A tile more than half grass is grass.
PATHS = {'primary/general': {0x0dc, 0x0e4, 0x0d4, 0x0db, 0x0dd, 0x0d5, 0x0e3, 0x0e5, 0x0d3, 0x1e6, 0x1e5, 0x1e7, 0x102, 0x103, 0x104, 0x105,
                             0x0d9, 0x0d1, 0x0e1, 0x0da, 0x0d0, 0x0fe, 0x0e2, 0x0d8, 0x0ff, 0x0d2, 0x0e0},
         'secondary/sevii_islands_123': {0x11a, 0x11b, 0x117, 0x11c},
         'secondary/fuchsia_city': {0x0ba, 0x0b0, 0x0b1, 0x0ae, 0x0af}}
SECONDARY = 640      # the first metatile number of a map's second tileset


TOP_BESIDE, TOP_CELLS = 2, 20      # a rock tile is a top when at most 2 in 100 of its 20 or more cells lie beside a walked or water cell
WET_BEHAVIOURS = (0x10, 0x11, 0x12, 0x13, 0x15)
# Tiles that draw the plain flat top, looked at in FireRed's own pictures, which the count of tops() cannot tell: too few cells of a tile,
# or a few of them beside a walked cell.
TOP_PICTURES = {('primary/general', m) for m in (0x6b, 0xba, 0xbb)} | {('secondary/sevii_islands_123', m) for m in (0x33c, 0x33d, 0x36b)}


def _rock(place, index):
    """(tileset, metatile) of cell `index` where FireRed's lists call its tile rock, else None."""
    mid, tilesets = place['cells'][index] & METATILE, place.get('tilesets') or ()
    second = mid >= SECONDARY
    if len(tilesets) <= second:
        return None
    key = tilesets[second], mid
    return key if mid in (place.get('stone_metatiles') or ()) or LOOKED_AT.get(key) == 'r' else None


def tops(places):
    """{(tileset, metatile)}: the tiles FireRed draws the flat top of a mass of rock with: rock that all but never lies beside a walked or water
    cell of `places`, so it is the inside of the mass."""
    seen, beside = {}, {}
    for place in places:
        tiles, cells = place.get('tiles'), place.get('cells')
        if not (tiles and cells):
            continue
        w, h = len(tiles[0]), len(tiles)
        behaviors = place.get('behaviors') or [0] * len(cells)
        open_ = lambda x, z: 0 <= x < w and 0 <= z < h and ((cells[z * w + x] >> 10) & 3 == 0 or behaviors[z * w + x] in WET_BEHAVIOURS)
        for z in range(h):
            for x in range(w):
                key = _rock(place, z * w + x)
                if key is None or open_(x, z):
                    continue
                seen[key] = seen.get(key, 0) + 1
                beside[key] = beside.get(key, 0) + any(open_(x + a, z + b) for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    return {key for key, n in seen.items() if key in TOP_PICTURES or n >= TOP_CELLS and 100 * beside[key] <= TOP_BESIDE * n}


def south_walls(places):
    """{(tileset, metatile)}: the tiles FireRed draws a mass of rock's south wall with, told as tops() tells a top: of 20 or more cells, half
    or more have a walked or water cell south of them and at most 2 in 100 one north of them."""
    seen, south, north = {}, {}, {}
    for place in places:
        tiles, cells = place.get('tiles'), place.get('cells')
        if not (tiles and cells):
            continue
        w, h = len(tiles[0]), len(tiles)
        behaviors = place.get('behaviors') or [0] * len(cells)
        open_ = lambda x, z: 0 <= x < w and 0 <= z < h and ((cells[z * w + x] >> 10) & 3 == 0 or behaviors[z * w + x] in WET_BEHAVIOURS)
        for z in range(h):
            for x in range(w):
                key = _rock(place, z * w + x)
                if key is None or open_(x, z):
                    continue
                seen[key] = seen.get(key, 0) + 1
                south[key] = south.get(key, 0) + open_(x, z + 1)
                north[key] = north.get(key, 0) + open_(x, z - 1)
    return {key for key, n in seen.items() if n >= TOP_CELLS and 2 * south[key] >= n and 100 * north[key] <= TOP_BESIDE * n}


def south_rows(place, cells, found):
    """Rows like the zone's `cells`: 'S' on a shut cell of one of the south-wall tiles `found`, else ' '."""
    return [row.replace('T', 'S') for row in top_rows(place, cells, found)]


def top_rows(place, cells, found):
    """Rows like the zone's `cells`: 'T' on a shut cell of one of the top tiles `found`, else ' '."""
    width = len(cells[0])
    return [''.join('T' if c == '#' and _rock(place, z * width + x) in found else ' ' for x, c in enumerate(row)) for z, row in enumerate(cells)]


# FireRed's south wall by tile, looked at in FireRed's pictures: the face, its corners, and on rock the wall's cut ends (BUG-5e1a7bc1)
FACE_PICTURES = ({('primary/general', m) for m in (0x78, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x90, 0x92, 0xa8, 0xaa)}
                 | {('secondary/sevii_islands_123', m) for m in (0x35b, 0x35c, 0x35d, 0x358, 0x359, 0x35a, 0x33e, 0x33f, 0x345, 0x347, 0x335, 0x334)})


def face_rows(place, cells):
    """Rows like the zone's `cells`: 'U' on a shut cell of one of FireRed's south-wall tiles, else ' '."""
    tilesets, width = place.get('tilesets') or (), len(cells[0])

    def key(index):
        tile = place['cells'][index] & METATILE
        return (tilesets[tile >= SECONDARY], tile) if len(tilesets) > (tile >= SECONDARY) else None
    return [''.join('U' if c == '#' and key(z * width + x) in FACE_PICTURES else ' ' for x, c in enumerate(row)) for z, row in enumerate(cells)]


# FireRed's rock is a contour map (BUG-5e1a7bc1, design/rock-steps-joints-1231.md): which sides of each rock tile bear a drawn line, by the
# side's place on a number pad ('4' west, '8' north, '7' north-west); '5' a top or an inner turn, which bears none. The cell stands on the
# line's high side. Read from which tiles stand beside which, over the places Let's Go lacks.
def _lines():
    tiles = {'primary/general': {'4': (0x70, 0x73, 0x88, 0xa0, 0xa1, 0x1f5, 0x20f), '6': (0x72, 0x75, 0x8a, 0xa2, 0x1f6), '2': (0x79, 0x7c),
                                 '1': (0x78, 0x7b, 0x90, 0xa8), '3': (0x7a, 0x7d, 0x92, 0xaa), '8': (0x69, 0x6c, 0x81, 0x99, 0x10f, 0x27b),
                                 '7': (0x68, 0x6b, 0x80, 0x98, 0x117, 0x27a), '9': (0x6a, 0x6d, 0x82, 0x9a, 0x11f, 0x27c),
                                 '5': (0x71, 0xb2, 0xb3, 0xba, 0xbb)},
             'secondary/sevii_islands_123': {'4': (0x336, 0x34e, 0x350, 0x353, 0x354), '6': (0x337, 0x34f, 0x352, 0x355), '2': (0x359, 0x35c),
                                             '1': (0x33e, 0x345, 0x358, 0x35b), '3': (0x33f, 0x347, 0x35a, 0x35d), '8': (0x36b, 0x371),
                                             '7': (0x35e, 0x370), '9': (0x36c, 0x372), '5': (0x351, 0x334, 0x335, 0x33c, 0x33d)},
             'secondary/sevii_islands_45': {'8': (0x305,)}}
    return {(tileset, metatile): code for tileset, codes in tiles.items() for code, metatiles in codes.items() for metatile in metatiles}


LINES = _lines()
# two lines that run into one rim: BB beside BB, or BA beside BA. The outer tile (the west BB, the east BA) is its own line's alone
RIM_PAIRS = {('primary/general', 0xbb): (1, 'b'), ('primary/general', 0xba): (-1, 'a')}


def line_rows(place, cells):
    """Rows like the zone's `cells`: LINES' code on a shut cell of one of FireRed's rock tiles, 'b' or 'a' on the outer tile of a rim pair,
    else ' '."""
    tilesets, width = place.get('tilesets') or (), len(cells[0])

    def key(x, z):
        tile = place['cells'][z * width + x] & METATILE
        return (tilesets[tile >= SECONDARY], tile) if len(tilesets) > (tile >= SECONDARY) else None

    def code(x, z):
        tile = key(x, z)
        step, outer = RIM_PAIRS.get(tile, (0, None))
        if outer and 0 <= x + step < width and cells[z][x + step] == '#' and key(x + step, z) == tile:
            return outer
        return LINES.get(tile, ' ')
    return [''.join(code(x, z) if c == '#' else ' ' for x, c in enumerate(row)) for z, row in enumerate(cells)]


# FireRed's rim rock over water, looked at in FireRed's pictures: the pale top of a mass at its north edge, and its two cut corners
RIM_PICTURES = {('primary/general', m) for m in (0x10f, 0x117, 0x11f)}


def rim_rows(place, cells):
    """Rows like the zone's `cells`: 'R' on a shut cell of one of FireRed's rim-rock tiles over water, else ' '."""
    tilesets, width = place.get('tilesets') or (), len(cells[0])

    def key(index):
        tile = place['cells'][index] & METATILE
        return (tilesets[tile >= SECONDARY], tile) if len(tilesets) > (tile >= SECONDARY) else None
    return [''.join('R' if c == '#' and key(z * width + x) in RIM_PICTURES else ' ' for x, c in enumerate(row)) for z, row in enumerate(cells)]


def skied(place, zone):
    """`zone` with each shut cell FireRed draws as open sky outside it (' ' in its cells and walls): no floor and nothing standing there, so no
    mass of rock is raised where the place stands in the sky (open_sky.py)."""
    import open_sky
    cells = zone['cells']
    sky = open_sky.cells(place, len(cells[0]) if cells else 0)
    open_ = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and (x, z) in sky}
    if not open_:
        return zone
    blank = lambda rows: [''.join(' ' if (x, z) in open_ else c for x, c in enumerate(row)) for z, row in enumerate(rows)]
    return dict(zone, **{key: blank(zone[key]) for key in ('cells', 'walls') if zone.get(key)})


def path(place, index):
    """Whether FireRed draws a path on cell `index` of the place."""
    mid, tilesets = place['cells'][index] & METATILE, place.get('tilesets') or ()
    second = mid >= SECONDARY
    return len(tilesets) > second and mid - SECONDARY * second in PATHS.get(tilesets[second], ())


WATER_TERRAIN, TERRAIN_AT, PRIMARY = 2, 9, 640      # a metatile's attribute word: its terrain's bits; the metatiles of a map's first tileset
BORDER_KINDS = {'t': 't', 'b': 'b', 'f': 'f', 'r': 'r', 'w': '~'}      # a rock in water is the sea; a house front, a sign or a path is ground


def border(place, attributes):
    """FireRed's border block of a place (four metatiles, two by two, in row order) as four letters: 't' tree, 'b' hedge, 'f' fence, 'r' rock, as
    the walls name them; '~' water; '.' ground. `attributes`: world.json `metatile_attributes`. None where the place has no 2 x 2 block."""
    block, tilesets = place.get('border') or (), place.get('tilesets') or ()
    if len(block) != 4:
        return None
    out = ''
    for word in block:
        mid = word & METATILE
        kind = next((k for k, key in LISTS if mid in (place.get(key) or ())), None) or next((LOOKED_AT[t, mid] for t in tilesets if (t, mid) in LOOKED_AT), None)
        words = attributes.get(tilesets[int(mid >= PRIMARY)], ()) if len(tilesets) > int(mid >= PRIMARY) else ()
        at = mid - PRIMARY * int(mid >= PRIMARY)
        if not kind and at < len(words) and (words[at] >> TERRAIN_AT) & WATER_TERRAIN:
            kind = 'w'
        out += BORDER_KINDS.get(kind, '.')
    return out


# The tiles FireRed draws a single boulder with (BUG-5e1a7bbb): one of a cell each, and a block two wide of rounded corners, its sides between
# them where it is taller than two. A cliff's own corner or side run has no other half beside it.
STONES = {('primary/general', m) for m in (0x9f, 0xaf, 0xb7)} | {('secondary/sevii_islands_123', m) for m in (0x344, 0x356, 0x357)} \
    | {('secondary/sevii_islands_45', m) for m in (0x309, 0x30a)} \
    | {('secondary/' + t, m) for t in ('cave', 'navel_rock', 'rock_tunnel') for m in (0x282, 0x283)} \
    | {('secondary/seafoam_islands', m) for m in (0x282, 0x283, 0x33F, 0x342, 0x344, 0x347, 0x34F, 0x352, 0x354, 0x35C, 0x35E, 0x35F, 0x362,
                                                  0x363, 0x370, 0x371, 0x372, 0x373, 0x374)} \
    | {('secondary/seafoam_islands', 0x29F)} \
    | {('secondary/mt_ember', m) for m in (0x282, 0x283, 0x29F, 0x2A7)} | {('secondary/navel_rock', 0x317)} \
    | {('secondary/' + t, 0x28E) for t in ('cave', 'navel_rock', 'mt_ember', 'seafoam_islands')}      # a cave's boulder and its pebbles, Icefall's of ice; 0x28E: the rock under a ladder's head (BUG-5e1a7c44)
# A thing FireRed draws on a cell of rock, looked at in its tiles: the two stone posts beside the Dotted Hole's door. No mass of rock is raised
# over one (R15): it takes 'w', as a boulder's cell does.
POSTS = {('secondary/sevii_islands_67', m) for m in (0x32e, 0x367)}
BLOCKS = [((0x98, 0x9a), (0xa0, 0xa2), (0xa8, 0xaa)), ((0x68, 0x6a), (0x70, 0x72), (0x78, 0x7a)), ((0x80, 0x82), (0x88, 0x8a), (0x90, 0x92))]
# A boulder FireRed draws as a block of two by two in one set's own tiles, its head's two and its foot's: Icefall Cave's great peak (BUG-5e1a7c44).
# Every cell of it is the one boulder's: none is a small stone of its own.
PEAKS = {'secondary/seafoam_islands': ((0x348, 0x349), (0x374, 0x29A))}


def bouldered(place, cells, walls):
    """(`walls` with 'w', a low rock, on every cell FireRed draws a boulder on, so no mass of rock is raised there, [[x, z, wide, deep]] of the
    boulders)."""
    width, tilesets = len(cells[0]), place.get('tilesets') or ()

    def tile(x, z):
        return place['cells'][z * width + x] & METATILE if 0 <= x < width and 0 <= z < len(cells) and cells[z][x] == '#' else None
    found = []
    peaks = [(x, z) for z, row in enumerate(cells) for x, _ in enumerate(row) for t in tilesets if t in PEAKS
             and (tile(x, z), tile(x + 1, z)) == PEAKS[t][0] and (tile(x, z + 1), tile(x + 1, z + 1)) == PEAKS[t][1]]
    found += [[x, z, 2, 2] for x, z in peaks]
    peaked = {(x + a, z + b) for x, z in peaks for a in (0, 1) for b in (0, 1)}
    for z, row in enumerate(cells):
        for x, c in enumerate(row):
            top = (tile(x, z), tile(x + 1, z))
            if (x, z) not in peaked and any((t, top[0]) in STONES for t in tilesets):
                found.append([x, z, 1, 1])
            for head, side, foot in BLOCKS:
                if top != head:
                    continue
                last = z + 1
                while (tile(x, last), tile(x + 1, last)) == side:
                    last += 1
                if (tile(x, last), tile(x + 1, last)) == foot:
                    found.append([x, z, 2, last - z + 1])
    letters = [list(row) for row in walls]
    for x, z in ((x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if any((t, tile(x, z)) in POSTS for t in tilesets)):
        letters[z][x] = 'w'
    for x, z, wide, deep in found:
        for k in range(deep):
            letters[z + k][x:x + wide] = 'w' * wide
    return [''.join(row) for row in letters], found


# The tiles FireRed draws small broken stones with (BUG-5e1a7c4c, rule R1): 0x283 of the rocky sets and Navel Rock's pebble heap; Seafoam's
# 0x283 is one lump under snow (SNOW_LUMPS), no rubble.
RUBBLE = {('secondary/' + t, 0x283) for t in ('cave', 'navel_rock', 'rock_tunnel', 'mt_ember')} | {('secondary/navel_rock', 0x317)}


def rubble(place, cells, found):
    """[[x, z]] of the boulders `found` (bouldered()) that FireRed draws as small rubble (RUBBLE), not one big rock."""
    width = len(cells[0])
    return [[x, z] for x, z, wide, _ in found
            if wide == 1 and any((t, place['cells'][z * width + x] & METATILE) in RUBBLE for t in place.get('tilesets') or ())]


# FireRed's lumps of snow on an ice cave's floor, white from the crown down over a blue foot; its other rocks there wear snow on the head
# only (BUG-5e1a7c4b)
SNOW_LUMPS = {('secondary/seafoam_islands', m) for m in (0x283, 0x33F, 0x347, 0x34F, 0x370, 0x371, 0x372)}


def snow_lumps(place, cells, found):
    """[[x, z]] of the boulders `found` (bouldered()) that FireRed draws as a white lump (SNOW_LUMPS), not a capped rock."""
    width = len(cells[0])
    return [[x, z] for x, z, wide, _ in found
            if wide == 1 and any((t, place['cells'][z * width + x] & METATILE) in SNOW_LUMPS for t in place.get('tilesets') or ())]


# The tiles of the Seafoam set FireRed draws white on a shut cell: seven tenths of each, or a lump of snow on white (BUG-5e1a7c4b)
SNOW_WHITE = {0x289, 0x291, 0x2C8, 0x2C9, 0x2CA, 0x2CF, 0x2D7, 0x2DF, 0x30B, 0x355, 0x356}


def snow_white(place, cells):
    """[[x, z]] of the shut cells FireRed draws white (SNOW_WHITE): snow covers them, the wall's foot included."""
    if 'secondary/seafoam_islands' not in (place.get('tilesets') or ()):
        return []
    width = len(cells[0])
    return [[x, z] for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and place['cells'][z * width + x] & METATILE in SNOW_WHITE]


# Navel Rock's slate (BUG-5e1a7c4c): its tiles FireRed paints with palette 12 and none of the white rock's palette 8, and 0x338, the
# base's one dark tile of palette 6. Its boulders there are dark on purpose.
SLATE = {0x2f2, 0x302, *range(0x30b, 0x30e), *range(0x310, 0x313), 0x314, 0x316, 0x317, 0x31a, 0x31b, *range(0x320, 0x33c), 0x340}


def slate(place, cells):
    """[[x, z]] of the shut cells FireRed draws slate (SLATE)."""
    if 'secondary/navel_rock' not in (place.get('tilesets') or ()):
        return []
    width = len(cells[0])
    return [[x, z] for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and place['cells'][z * width + x] & METATILE in SLATE]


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
            behaviors, tilesets = place.get('behaviors') or (), place.get('tilesets') or ()
            kind = next(('h' for t in tilesets if (t, mid) in BUILDING), None) or next((k for k, key in LISTS if mid in (place.get(key) or ())), None) \
                or (BEHAVES.get(behaviors[y * width + x]) if behaviors else None) or next((LOOKED_AT[t, mid] for t in tilesets if (t, mid) in LOOKED_AT), None)
            wet = any(0 <= y + b < len(cells) and 0 <= x + a < width and cells[y + b][x + a] == '~' for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1)))
            # sand by its tile: FireRed's path on a blocked cell is the path's end, seen on past a way out (BUG-5e1a7bc4)
            line += kind or ('w' if wet else 'g' if path(place, y * width + x) else '?')
        out.append(line)
    return out
