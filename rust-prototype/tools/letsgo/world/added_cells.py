"""(FORM.md, "Added zones") The cell table of a place Let's Go lacks: what FireRed's own cells say its ground is, how high each cell lies and what
a shut cell is, for the zone file's own keys (`floor`, `floor_kinds`, `heights`, `walls`). Pure: a FireRed place as the world stage holds it, and its zone file.
The rules are those the 1.x importer used to read the same cells, copied here as data and small functions; nothing of it is called."""
import collections
import math
import re

MB_PUDDLE = 0x16
MB_TALL_GRASS, MB_MOUNTAIN_TOP, MB_SHALLOW_WATER, MB_SAND, MB_ICE, MB_THIN_ICE, MB_ROCK_STAIRS = 0x02, 0x0C, 0x17, 0x21, 0x23, 0x26, 0x2A
MB_LADDER, MB_FALL_WARP = 0x61, 0x66
MB_HOT_SPRINGS = 0x28
MB_PUDDLE = 0x16      # FireRed's small ponds, walked through (Four Island)
BATH = 40      # in hundredths of a cell: a hot spring's floor lies so far under its rim, the bathers' legs under the water
PUDDLE_DEPTH = 10      # a pond that is waded: feet wet, the water just under the lawn (BUG-5e1a7bc1: at the spa's depth the bank hid RED to the knees)
MB_WATERFALL = 0x13
MB_OPEN_WATER = (0x10, 0x11, 0x12, 0x15)      # a shut cell of one of these is a rock standing in the water (R15: by itself, no land)
MB_CAVE_DOOR = 0x60
MB_STRENGTH_BUTTON = 0x20      # a switch in the floor
BY_BEHAVIOUR = {MB_TALL_GRASS: 'tallgrass', MB_SHALLOW_WATER: 'sand', MB_PUDDLE: 'sand', MB_SAND: 'sand', MB_MOUNTAIN_TOP: 'rock', MB_ROCK_STAIRS: 'stairs',
                MB_ICE: 'ice', MB_THIN_ICE: 'thin_ice', MB_LADDER: 'ladder', MB_FALL_WARP: 'pit',
                MB_WATERFALL: 'waterfall'}
BLOCKED_SIDE = {0x30: (1, 0), 0x31: (-1, 0), 0x32: (0, -1), 0x33: (0, 1)}      # a behaviour that lets nobody cross that side of its cell
# FireRed's metatiles by tileset: the Sevii piers' planks, the sand it draws with no sand behaviour, a mountain's bare rock.
PLANKS = {'primary/general': frozenset((0x1BD, 0x1BE, 0x1BF, 0x1C5, 0x1C6, 0x1C7)), 'secondary/sevii_islands_123': frozenset((692, 693, 694)),
          'secondary/sevii_islands_45': frozenset((760, 761, 762)), 'secondary/sevii_islands_67': frozenset((739, 740, 741))}
# (0xD9 is no such sand: it is the middle of FireRed's path, three by three; as sand it cut one sandy ground in two, BUG-5e1a7c26.)
# 0x1E5 to 0x1E7 are its edges between sand and lawn: an edge tile takes one of the two grounds it joins, never a third (laid as path they
# were hard brown squares in Treasure Beach's lawn, BUG-5e1a7bc6)
SAND_TILES = {'primary/general': frozenset((0x1E5, 0x1E6, 0x1E7)),
              'secondary/cave': frozenset((0x2F3, 0x2F4, 0x2F5, 0x2FB, 0x2FC, 0x2FD, 0x303, 0x304, 0x305)),      # Lost Cave's yellow patch
              # Altering Cave's patch of rippled sand, in Rock Tunnel's tiles (BUG-5e1a7c2c)
              'secondary/rock_tunnel': frozenset((0x2F3, 0x2F4, 0x2F5, 0x2F8, 0x2F9, 0x2FB, 0x2FC, 0x2FD, 0x300, 0x303, 0x304, 0x305))}
# Tanoby Key's floor is sand in Diglett's Cave's tiles, the plain patch and its edges to the dirt (BUG-5e1a7c34); Diglett's Cave's two
# entrances draw a few too.
SAND_TILES['secondary/digletts_cave'] = frozenset((0x2F3, 0x2F4, 0x2F5, 0x2FB, 0x2FC, 0x2FD, 0x303, 0x304, 0x305))
# FireRed's ragged patch of brown earth on a cave's sand, three tiles by two, north row then south: it is drawn on the sand, so its cells
# are sand and the patch is laid as a mark of its own outline (BUG-5e1a7c34, Tanoby Key: laid by whole cells it was a hard slab with a square
# of sand cut out of it).
WORN_PATCHES = {'secondary/digletts_cave': ((0x301, 0x304, 0x300), (0x2FD, 0x287, 0x2FB))}
# A half-round blue pool at a wall's foot, two tiles wide, west then east: Ruby Path's (BUG-5e1a7c34).
WALL_POOLS = {'secondary/mt_ember': (0x2F6, 0x2F7)}
# The yellow-green growth FireRed draws on an icy cave's floor, in Seafoam's tiles: walked and met as the floor, another ground to the eye
# (BUG-5e1a7c4b).
GROWTH_TILES = {'secondary/seafoam_islands': frozenset((0x2F3, 0x2F8, 0x2FB, 0x2FC, 0x2FD, 0x300, 0x303, 0x304, 0x305))}
# FireRed's sand drawn under a thing's foot on a metatile of its own: the pillar's two walked corners in the Memorial Pillar's ring of path.
SAND_PATH = {'secondary/sevii_islands_45': frozenset((0x2C2, 0x2CA))}
BARE_ROCK = {'secondary/sevii_islands_123': frozenset((0x334, 0x335, 0x336, 0x337, 0x33C, 0x33D, 0x33E, 0x33F, 0x351, 0x353, 0x355, 0x357, 0x359,
                                                       0x35B, 0x35C, 0x35D, 0x35E, 0x36B, 0x36C, 0x370, 0x371, 0x372))}
# DEOXYS's burnt ground: FireRed draws it grey and stony, unlike any path or mountain top of the islands (BUG-5e1a7c48); two of its tiles
# (the tip and the middle) are walked with no behaviour. Its own kind, worn in a cave's grey floor (dress.json), else as rock is.
GREY_STONE = {'secondary/sevii_islands_67': frozenset((0x329, 0x32B, 0x32C, 0x32D, 0x331, 0x332, 0x333, 0x339, 0x33A, 0x33B, 0x359, 0x35A))}
# What FireRed draws as sand on a mountain's top (behaviour MB_MOUNTAIN_TOP says only how it is walked: Mt. Ember's way, Sevault Canyon's and
# Ruin Valley's floors and their edges to lawn). Laid as rock, the way and the shut tops beside it were one brown floor (BUG-5e1a7c39).
# The rest of the mountain tops (Birth Island's grey stone) is rock.
MOUNTAIN_SAND = {'primary/general': frozenset((0x207,)),
                 'secondary/sevii_islands_123': frozenset((0x2C1, 0x37C, 0x37D, 0x37E, 0x384, 0x385, 0x386, 0x38C, 0x38D, 0x38E, 0x390, 0x391, 0x392, 0x393)),
                 'secondary/sevii_islands_67': frozenset((*range(0x340, 0x347), *range(0x348, 0x34B), *range(0x350, 0x353)))}
# FireRed's pale ground in a cave, by the tileset that draws it (the ring round the gems' stones, its pale patches): a paler floor than
# the rest (BUG-5e1a7c22). The Dotted Hole's floors and its Sapphire Room wear their cave's dry pale stone (ice there read as rain).
PALE_GROUND = {'secondary/mt_ember': frozenset((0x2F3, 0x2F4, 0x2F5, 0x2F8, 0x2F9, 0x2FB, 0x2FC, 0x2FD, 0x300, 0x301, 0x303, 0x304, 0x305,
                                               0x320, 0x322, 0x32C, 0x32D)),      # (the last four: the Ember Spa's speckled walk)
               'secondary/navel_rock': frozenset((0x2F3, 0x2F4, 0x2F5, 0x2FB, 0x2FD, 0x303, 0x304, 0x305, 0x341, 0x343, 0x345, 0x346, 0x348,
                                                  0x349, 0x34A, 0x34B, 0x34C, 0x34D, 0x34E, 0x34F))}
# The rim tile of a plateau FireRed also draws round a mountain's sand way: the sand way's edge only where the map's own tileset draws such a
# way (MOUNTAIN_SAND); elsewhere (the Safari's raised ways) it is the path it rims, the same tan with a thin line.
MOUNTAIN_RIM = 0x207
# The three tiles FireRed draws one long braille plate with, west to east (any other braille cell is a plate of its own).
LONG_PLATE = (0x350, 0x351, 0x352)
METATILE = 0x3FF
# the ground of a place where no rule names another
PLAIN = {'town': 'grass', 'route': 'grass', 'cave': 'cave'}
LETTERS = {'grass': 'g', 'tallgrass': 't', 'sand': 's', 'path': 'p', 'rock': 'r', 'stairs': 'x', 'plank': 'k', 'ice': 'i', 'thin_ice': 'n',
           'cave': 'c', 'ground': 'f', 'ladder': 'l', 'ladder_up': 'u', 'pit': 'o', 'waterfall': 'a', 'pale': 'e',
           'greystone': 'y', 'growth': 'm'}
DROPS = {'>': (1, 0), '<': (-1, 0), '^': (0, -1), 'v': (0, 1)}      # a ledge's letter in `cells` -> the way down
LEDGE_CLIMB, LEDGE_STEP = 25, 50      # in hundredths of a cell: a ledge's high side stands this far over its low one, else it is set the step over it
FLIGHT_CLIMB, FLIGHT_STEP = 50, 100      # the same for the head of a flight of rock stairs in a cave
OPEN_STEP = 50      # in a town or on a route a flight climbs this for each cell of its length (Let's Go's ramps)
BANK = 31      # how far the land of a place with water lies over it: made_water's SINK and the band's rise
SIDES = ((0, -1), (1, 0), (0, 1), (-1, 0))


LEDGE_WEST_FACE, LEDGE_WEST_CORNER = 112, 120      # primary/general: a ledge's west face, and where it turns into the south one
LEDGE_EAST_CORNER = 122      # primary/general: where a ledge's south face turns up into its east one
BANK_FACES = (180, 181)      # primary/general: the middle of an earth bank's south face
SLANTS = {'primary/general': {0x27A: 1, 0x27C: -1, 0x117: 1, 0x11F: -1},      # half sea, half cliff, at 45 degrees: land east (1) or west
          'secondary/sevii_islands_123': {0x370: 1, 0x372: -1}}
# FireRed's corner tiles cut at 45 degrees on walked ground (BUG-5e1a7bc1): half the cell shows the ground behind; the rock lies east (1) or west
CUTS = {'primary/general': {0x068: 1, 0x06A: -1, 0x080: 1, 0x082: -1, 0x098: 1, 0x09A: -1},
        'secondary/sevii_islands_123': {0x360: 1, 0x362: -1, 0x35E: 1, 0x36C: -1, 0x348: 1, 0x34A: -1}}
# FireRed's flanks of a mass's top (rule X, BUG-5e1a7bc1): 'W' the west band, the flank of the top EAST of it; 'E' the east band, of the top
# west of it
BANDS = {'primary/general': {0x070: 'W', 0x073: 'W', 0x088: 'W', 0x0A0: 'W', 0x072: 'E', 0x075: 'E', 0x08A: 'E', 0x0A2: 'E'},
         'secondary/sevii_islands_123': {0x336: 'W', 0x34E: 'W', 0x350: 'W', 0x353: 'W', 0x354: 'W', 0x337: 'E', 0x34F: 'E', 0x352: 'E',
                                         0x355: 'E'}}


def ground_tile(tilesets, metatile):
    """The ground a tile table names for this tile whatever its behaviour ('greystone', 'path', 'plank', 'sand', 'rock', 'pale'), else None."""
    tables = (('greystone', GREY_STONE), ('path', SAND_PATH), ('plank', PLANKS), ('sand', SAND_TILES), ('rock', BARE_ROCK), ('pale', PALE_GROUND),
              ('sand', MOUNTAIN_SAND))
    return next((kind for kind, table in tables if any(metatile in table.get(t, ()) for t in tilesets or ())), None)


def _ground(place, zone, x, z):
    """The kind of ground on a walked cell: its behaviour first, then its metatile, else a path the zone already names, else the place's own."""
    at = z * zone['width'] + x
    if place['behaviors'][at] == MB_MOUNTAIN_TOP:
        metatile = place['cells'][at] & METATILE
        tilesets = place.get('tilesets') or ()
        if metatile == MOUNTAIN_RIM and not any(tileset in MOUNTAIN_SAND for tileset in tilesets if tileset != 'primary/general'):
            return 'path'
        if any(metatile in MOUNTAIN_SAND.get(tileset, ()) for tileset in tilesets):
            return 'sand'
    if any(place['cells'][at] & METATILE in GREY_STONE.get(tileset, ()) for tileset in place.get('tilesets') or ()):
        return 'greystone'
    kind = BY_BEHAVIOUR.get(place['behaviors'][at])
    if kind:
        return kind
    metatile = place['cells'][at] & METATILE
    for name, table in (('path', SAND_PATH), ('plank', PLANKS), ('sand', SAND_TILES), ('rock', BARE_ROCK), ('growth', GROWTH_TILES)):
        if any(metatile in table.get(tileset, ()) for tileset in place.get('tilesets') or ()):
            return name
    old = zone.get('floor')
    if old and zone.get('floor_kinds', {}).get(old[z][x]) == 'path':
        return 'path'
    if zone.get('kind') == 'cave':
        tilesets = place.get('tilesets') or ()
        pale = {m for tileset in tilesets for m in PALE_GROUND.get(tileset, ())}
        if metatile in pale and sum(cell & METATILE in pale for cell in place['cells']) > 1:      # one alone is a fleck of the plain floor
            return 'pale'
    return PLAIN.get(zone.get('kind'), 'ground')


LADDERS_UP = frozenset((0x296, 0x297, 0x337))      # FireRed's metatiles that draw a ladder going up (0x285 and 0x2AF: down)


def _floor_of(name):
    """The floor a map's name says (`_2f` is 2, `_b1f` is -1), or None."""
    found = re.search(r'_(b?)(\d+)f(?=_|$)', name or '')
    return None if not found else -int(found[2]) if found[1] else int(found[2])


def _up_ladders(place):
    """The ladder cells whose warp leads to a higher floor: a ladder that only goes up has no opening in the floor. Where a name has no floor
    number (BUG-5e1a7bda: Dotted Hole's Sapphire room, Navel Rock's fork), FireRed's own tile says it."""
    own = _floor_of(place.get('id'))
    out = set()
    for warp in place.get('warps', ()):
        there = _floor_of(warp.get('map'))
        if own is not None and there is not None:
            up = there > own
        else:
            x, z = warp['at']
            up = place['cells'][z * len(place['tiles'][0]) + x] & METATILE in LADDERS_UP
        if up:
            out.add(tuple(warp['at']))
    return out


def _around(cell):
    return ((cell[0] + dx, cell[1] + dz) for dx, dz in SIDES)


def _levels(place, width, cells):
    """{cell: level}: `cells` (walked, no ledge and no stairs) joined side by side at one elevation across no one-way edge; a cell of elevation
    0 or 15 (FireRed's any) joins whichever it touches."""
    behaviours = place['behaviors']
    elevation = lambda c: place['cells'][c[1] * width + c[0]] >> 12
    shut = lambda c: BLOCKED_SIDE.get(behaviours[c[1] * width + c[0]])
    out, count = {}, 0
    for first in sorted(cells, key=lambda c: (elevation(c) in (0, 15), c[1], c[0])):
        if first in out:
            continue
        own, stack = elevation(first), [first]
        out[first] = count
        while stack:
            a = stack.pop()
            for c in _around(a):
                d = c[0] - a[0], c[1] - a[1]
                if c in cells and c not in out and elevation(c) in (own, 0, 15) and shut(a) != d and shut(c) != (-d[0], -d[1]):
                    out[c] = count
                    stack.append(c)
        count += 1
    return out


def _flights(stairs):
    """[(x, northmost z, southmost z)]: each run of stair cells in a column; a flight climbs north."""
    out = []
    for x, z in sorted(stairs):
        if (x, z - 1) not in stairs:
            end = z
            while (x, end + 1) in stairs:
                end += 1
            out.append((x, z, end))
    return out


def _lawn_pits(rows, walls, heights):
    """Raises in `heights` a shut cell of a town or a route that is no rock and has higher ground on two or more sides, to the lowest of
    those: a fir or a hedge at a lawn's edge took the height of the walk below the cliff and lay as a square pit in the lawn (Five Isle
    Meadow (16, 21), BUG-5e1a7bfb)."""
    pits = [(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '#' and walls[z][x] not in 'r w' and (x, z) in heights]
    moved = True
    while moved:
        moved = False
        for c in pits:
            higher = [heights[n] for n in _around(c) if heights.get(n, 0) > heights[c] and 0 <= n[1] < len(rows) and 0 <= n[0] < len(rows[0])
                      and rows[n[1]][n[0]] != '~']
            if len(higher) > 1:
                heights[c] = min(higher)
                moved = True


def _raised(asked):
    """{level: its height over the lowest}: each (low, high, climb, step) sets the high one `step` over the low one where it does not already
    stand `climb` over it. An asking that would put a level above itself is left out. A level that stands over none and is joined to one
    other alone lies a `step` under it (Mt. Ember's terrace: its one flight goes up to ground raised by other ways, and it lay at 0, six
    cells down a pit with the camera in its wall, BUG-5e1a7bf9)."""
    above, kept = {}, []
    for low, high, climb, step in asked:
        seen, stack = set(), [high]
        while stack:
            a = stack.pop()
            if a not in seen:
                seen.add(a)
                stack += above.get(a, ())
        if low not in seen:
            above.setdefault(low, []).append(high)
            kept.append((low, high, climb, step))
    heights, moved = {}, True
    while moved:
        moved = False
        for low, high, climb, step in sorted(kept):      # a ledge and stairs on the same two levels: the step is the ledge's
            if heights.get(high, 0) - heights.get(low, 0) < climb:
                heights[high] = heights.get(low, 0) + step
                moved = True
    over = {high for _, high, _, _ in kept}
    for level in {low for low, _, _, _ in kept} - over:
        joined = {(high, step) for low, high, _, step in kept if low == level}
        if len({high for high, _ in joined}) == 1:
            high = next(iter(joined))[0]
            under = heights.get(high, 0) - max(step for _, step in joined)
            if under > heights.get(level, 0):
                heights[level] = under
    return heights


def _climbs(zone, cells):
    """(climb, step) of a flight `cells` long."""
    if zone.get('kind') in ('town', 'route'):
        return OPEN_STEP * cells, OPEN_STEP * cells
    return FLIGHT_CLIMB, FLIGHT_STEP


def _over_any(place, width, level, raised, named):
    """{level: height} for the levels no flight or ledge names that are walked into from another level's cell of elevation 0 or 15: there is
    no step there, so they lie as high as that ground. FireRed gives a walker behind a tall thing an elevation of its own for the drawing's
    sake (Memorial Pillar's tip), which lay at 0 as a square pit (BUG-5e1a7bc1)."""
    elevation = lambda c: place['cells'][c[1] * width + c[0]] >> 12
    shut = lambda c: BLOCKED_SIDE.get(place['behaviors'][c[1] * width + c[0]])
    got, moved = {}, True
    while moved:
        moved = False
        for c, n in sorted(level.items()):
            if n in named or n in got:
                continue
            for a in _around(c):
                d = c[0] - a[0], c[1] - a[1]
                other = level.get(a)
                if other not in (None, n) and elevation(a) in (0, 15) and shut(a) != d and shut(c) != (-d[0], -d[1]):
                    height = got.get(other, raised.get(other, 0) if other in named else None)
                    if height is not None:
                        got[n], moved = height, True
                        break
    return got


def _walked_heights(place, zone, walked, ledges, stairs):
    """{walked cell: height in hundredths, 0 the lowest land}."""
    level = _levels(place, zone['width'], walked - set(ledges) - stairs)
    asked = []
    for x, z0, z1 in _flights(stairs):
        low, high = level.get((x, z1 + 1)), level.get((x, z0 - 1))
        if low is not None and high is not None and low != high:
            asked.append((low, high, *_climbs(zone, z1 - z0 + 1)))
    for (x, z), (dx, dz) in sorted(ledges.items()):
        low, high = level.get((x + dx, z + dz)), level.get((x - dx, z - dz))
        if low is not None and high is not None and low != high:
            asked.append((low, high, LEDGE_CLIMB, LEDGE_STEP))
    raised = _raised(asked)
    raised.update(_over_any(place, zone['width'], level, raised, {n for low, high, _, _ in asked for n in (low, high)}))
    out = {c: raised.get(n, 0) for c, n in level.items()}
    for x, z0, z1 in _flights(stairs):
        low, high = out.get((x, z1 + 1)), out.get((x, z0 - 1))
        step = _climbs(zone, z1 - z0 + 1)[1]
        south = low if low is not None else (high - step if high is not None else 0)
        north = high if high is not None else south + step
        for z in range(z0, z1 + 1):      # the cell's middle on the slope
            out[(x, z)] = round(south + (north - south) * (z1 - z + 0.5) / (z1 - z0 + 1))
    for (x, z), (dx, dz) in sorted(ledges.items()):
        out[(x, z)] = out.get((x - dx, z - dz), out.get((x + dx, z + dz), 0))
    return out


def _dead_ends(place, zone, walked, wet):
    """The walked cells nothing comes to (no warp, no thing, on no side another map joins): their walk has no level of its own and lay at 0,
    and the rock about it took that. At the edge a stair stood upright before open sky; inside an open-air place, one cell shut in behind a bank put the lawn
    above it under the lawn below, and the bank faced nothing."""
    width, height = zone['width'], zone['height']
    joined = {c['direction'] for c in place.get('connections', ())}
    reached = {tuple(w['at']) for w in place.get('warps', ())} | {tuple(s['cell']) for s in zone.get('spots', ()) if s.get('cell')}
    bodies = list(_bodies(walked | wet))
    if not any(reached.intersection(body) for body in bodies):
        return set()      # a place with no way in or thing of its own says nothing of which walk is reached
    out = set()
    for body in bodies:
        sides = {side for x, z in body for side, at in (('west', x == 0), ('east', x == width - 1), ('north', z == 0), ('south', z == height - 1)) if at}
        open_air = zone.get('kind') in ('town', 'route')      # indoors and in caves only what lies at the edge: the walls there stand high
        if (sides or open_air) and not sides & joined and not reached.intersection(body) and not wet.intersection(body):
            out |= set(body)
    return out


def _bodies(wet):
    left = set(wet)
    while left:
        body = [left.pop()]
        for a in body:
            for c in _around(a):
                if c in left:
                    left.remove(c)
                    body.append(c)
        yield body


def _fall_blocks(place, width, height):
    """FireRed's falls, open and shut cells alike, each joined block once, the southernmost first."""
    left = {(x, z) for z in range(height) for x in range(width) if BY_BEHAVIOUR.get(place['behaviors'][z * width + x]) == 'waterfall'}
    return sorted(_bodies(left), key=lambda b: (-max(z for _, z in b), min(x for x, _ in b)))


def _lift_falls(place, zone, heights, blocks):
    """A fall is a flight of water: half a cell for each of its rows. A block that the made heights give no drop, under water or walked
    ground, gets it here: all that is joined to its head is lifted, and its cells take the slope. One that land or water leads round is
    left as it is (made_effects.falls_rows says so). -> the blocks under shut rock, which `table` slopes after the rock has its heights."""
    width, height, rows = zone['width'], zone['height'], zone['cells']
    rock = []
    for block in blocks:
        xs, z0, z1 = {x for x, _ in block}, min(z for _, z in block), max(z for _, z in block)
        head = [(x, z0 - 1) for x in xs if (x, z0 - 1) in heights]
        foot = [(x, z1 + 1) for x in xs if (x, z1 + 1) in heights]
        if not head:
            if z0 > 0:
                rock.append(block)
            continue
        if not foot or max(heights[c] for c in head) > min(heights[c] for c in foot):
            continue
        up, todo, inside = set(head), list(head), set(block)
        while todo:
            for x, z in _around(todo.pop()):
                if 0 <= x < width and 0 <= z < height and (x, z) not in up and (x, z) not in inside and rows[z][x] not in '# ':
                    up.add((x, z))
                    todo.append((x, z))
        if up & set(foot):
            continue
        low = min(heights[c] for c in foot)
        by = low + OPEN_STEP * (z1 - z0 + 1) - max(heights[c] for c in head)
        heights.update({c: heights[c] + by for c in up if c in heights})
        heights.update({(x, z): round(low + OPEN_STEP * (z1 - z + 0.5)) for x, z in block if (x, z) in heights})
    return rock


def _under_banks(place, width, height, rows, heights):
    """{shut cell: height} below FireRed's earth bank: its face is drawn on one cell and what lies south of it, down to the next walk, is the
    low ground. The ring fill gives a shut cell the highest walk near it, which took the drop behind whatever stands below the bank."""
    out = {}
    if (place.get('tilesets') or [''])[0] != 'primary/general':
        return out
    for i, word in enumerate(place['cells']):
        z, x = divmod(i, width)
        if word & 0x3ff not in BANK_FACES or rows[z][x] != '#' or (x, z - 1) not in heights:
            continue
        under = [(x, y) for y in range(z + 1, min(z + 5, height))]
        foot = next((c for c in under if c in heights), None)
        if foot and rows[foot[1]][foot[0]] != '~' and heights[foot] < heights[x, z - 1]:
            out.update({c: heights[foot] for c in under[:foot[1] - z - 1] if rows[c[1]][c[0]] == '#'})
    return out


def _behind_faces(place, width, height, rows, heights):
    """{shut cell: height} of FireRed's ledge face drawn down one column and the rock behind it, up to the next walk: all of it is the upper
    ground. The ring fill gave each cell the nearest walk's height, and the face stood high in some rows and low in others."""
    out = {}
    if (place.get('tilesets') or [''])[0] != 'primary/general':
        return out
    for z in range(height):
        for x in range(width):
            tile = place['cells'][z * width + x] & 0x3ff
            if tile not in (LEDGE_WEST_FACE, LEDGE_WEST_CORNER) or rows[z][x] != '#':
                continue
            past = next((i for i in range(x + 1, width) if rows[z][i] != '#'), None)
            if past is not None and rows[z][past] in '~ ':      # a ledge's upper ground is walked: the sea past a whole mountain is none (rule D)
                past = None
                if tile != LEDGE_WEST_CORNER:
                    continue
            if tile == LEDGE_WEST_CORNER:      # its own row is the south face: it takes what the face above it took
                top, past = out.get((x, z - 1)), x + 1
            else:
                top = heights.get((past, z)) if past is not None else None
            if top is not None and top > heights.get((x - 1, z), -math.inf):
                out.update({(i, z): top for i in range(x, past)})
    return out


def _east_corners(place, width, height, rows, heights):
    """{shut cell: height} of the corner where FireRed's south face turns up into the east one: the lower of the face beside it and the face
    above, where both stand higher than it. The ring fill gave it the low walk beside it and cut the corner out of the upper lawn."""
    out = {}
    if (place.get('tilesets') or [''])[0] != 'primary/general':
        return out
    for z in range(1, height):
        for x in range(1, width):
            beside = [(x - 1, z), (x, z - 1)]
            if place['cells'][z * width + x] & 0x3ff == LEDGE_EAST_CORNER and all(rows[cz][cx] == '#' for cx, cz in [(x, z), *beside]):
                low = min(heights.get(c, 0) for c in beside)
                if low > heights.get((x, z), 0):
                    out[x, z] = low
    return out


def _lying_heights(rows, walls, lying, heights, dead):
    """{cell: height} of the shut stair cells past a way out and of the ground behind them: a flight climbs OPEN_STEP a row, the north end
    higher as FireRed draws every stair, from the row beside a walk that is reached; what lies past its far end stands at the far end's level,
    so no flight ends in the air (BUG-5e1a7bc7, BUG-5e1a7bdb)."""
    height, width = len(rows), len(rows[0])
    inside = lambda x, z: 0 <= z < height and 0 <= x < width
    live = lambda x, z: inside(x, z) and rows[z][x] not in '#~ ' and (x, z) not in dead and (x, z) not in lying
    out = {}
    for flight in _bodies(lying):
        xs, zs = {x for x, _ in flight}, {z for _, z in flight}
        south, north = [(x, max(zs) + 1) for x in xs if live(x, max(zs) + 1)], [(x, min(zs) - 1) for x in xs if live(x, min(zs) - 1)]
        if not south and not north:
            continue
        up = 1 if south else -1
        anchor = max(heights.get(c, 0) for c in south or north)
        for x, z in flight:
            k = max(zs) - z if south else z - min(zs)
            out[x, z] = round(anchor + up * OPEN_STEP * (k + 0.5))
        far = anchor + up * OPEN_STEP * len(zs)
        past = min(zs) - 1 if south else max(zs) + 1
        todo, seen = [(x, past) for x in xs], set()
        while todo:
            x, z = todo.pop()
            if (x, z) in seen or (x, z) in flight or not inside(x, z) or (min(zs) <= z if south else z <= max(zs)):
                continue
            if not (rows[z][x] not in '#~ ' and (x, z) in dead or rows[z][x] == '#' and walls and walls[z][x] != 'r'):
                continue
            seen.add((x, z))
            out[x, z] = far
            todo += _around((x, z))
    return out


# The metatiles of a brick temple's door and the pillar at each side of it (Monean's stand on another ground: other numbers).
TEMPLE = {'secondary/sevii_islands_67': dict(door=(0x2E1, 0x33D), pillar=(0x2E0, 0x2E2, 0x33C, 0x33E))}


def _plates(place, zone, walked):
    """(lying, hung): the plates of a cave's braille messages (FireRed's `Braille` signs on its shut cells) as [x, z, cells wide], west to
    east. Lying: walked floor north and south of it, so it lies in the floor; hung: walked floor south of it alone, on a wall's face.
    None is left a block of rock (BUG-5e1a7c2a)."""
    width, rows = zone['width'], zone['cells']
    signs = {tuple(s['at']) for s in place.get('signs', ()) if 'Braille' in s.get('script', '')} if zone.get('kind') == 'cave' else set()
    lying, hung, done = [], [], set()
    for x, z in sorted(signs, key=lambda c: (c[1], c[0])):
        if (x, z) in done or rows[z][x] != '#' or (x, z + 1) not in walked:
            continue
        long = all((x + i, z) in signs and place['cells'][z * width + x + i] & METATILE == tile for i, tile in enumerate(LONG_PLATE))
        wide = len(LONG_PLATE) if long else 1
        done.update((x + i, z) for i in range(wide))
        (lying if (x, z - 1) in walked else hung).append([x, z, wide])
    return lying, hung


def table(place, zone):
    """The zone file's keys for an added place: `floor`, `floor_kinds`, `heights` (a shut cell takes the highest walked level nearest it, so
    that a mass of rock between two levels takes the higher) and, for a cave, `walls` (a town's and a route's are written with the zone)."""
    width, height, rows = zone['width'], zone['height'], zone['cells']
    every = [(x, z) for z in range(height) for x in range(width)]
    wet = {(x, z) for x, z in every if rows[z][x] == '~'}
    rocks = {(x, z) for x, z in every if rows[z][x] == '#' and place['behaviors'][z * width + x] in MB_OPEN_WATER}
    walked = {(x, z) for x, z in every if rows[z][x] not in '#~ '}
    ledges = {(x, z): DROPS[rows[z][x]] for x, z in walked if rows[z][x] in DROPS}
    kinds = {c: _ground(place, zone, *c) for c in walked}
    worn = []
    for tileset in place.get('tilesets') or ():
        if tileset in WORN_PATCHES:
            block = WORN_PATCHES[tileset]
            worn += [[x, z] for z in range(height - 1) for x in range(width - 2)
                     if all(place['cells'][(z + j) * width + x + i] & METATILE == block[j][i] for j in range(2) for i in range(3))]
    kinds.update({(x + i, z + j): 'sand' for x, z in worn for j in range(2) for i in range(3) if (x + i, z + j) in walked})
    # a round mark in the floor (FireRed's strength button) lies in the ground about it, never on a square of its own (BUG-5e1a7c76)
    marks = [c for c in walked if place['behaviors'][c[1] * width + c[0]] == MB_STRENGTH_BUTTON]
    for c in marks:
        about = collections.Counter(kinds[n] for n in _around(c) if n in kinds and n not in marks)
        if about:
            kinds[c] = about.most_common(1)[0][0]
    if zone.get('kind') == 'cave':      # a ledge's lip is drawn over the sand it lies in: between sand its cell is sand
        for (x, z), (dx, dz) in ledges.items():
            if kinds.get((x - dx, z - dz)) == 'sand' and kinds.get((x + dx, z + dz)) == 'sand':
                kinds[x, z] = 'sand'
    kinds.update({c: 'ladder_up' for c in _up_ladders(place) if kinds.get(c) == 'ladder'})
    # a cave's mouth has no ground of its own: it wears what leads into it (past a flight), where that is sand or rock
    for x, z in [c for c in walked if place['behaviors'][c[1] * width + c[0]] == MB_CAVE_DOOR]:
        y = z + 1
        while kinds.get((x, y)) == 'stairs':
            y += 1
        if kinds.get((x, y)) in ('sand', 'rock', 'greystone'):
            kinds[x, z] = kinds[x, y]
    stairs = {c for c in walked if kinds[c] == 'stairs' and c not in ledges}
    heights = _walked_heights(place, zone, walked, ledges, stairs)
    if wet:
        heights = {c: h + BANK for c, h in heights.items()}
        falls = {c for c in walked if kinds[c] == 'waterfall'}      # FireRed's fall is walked water: it is no shore of either pool
        for body in _bodies(wet | rocks):
            shore = [heights[n] for c in body for n in _around(c) if n in heights and n not in wet and n not in rocks and n not in falls]
            heights.update({c: max(min(shore) - BANK, 0) if shore else 0 for c in body})
        for x, z0, z1 in _flights(falls):      # down from the upper water (north) to the lower, the cell's middle on the slope
            if (x, z0 - 1) in wet and (x, z1 + 1) in wet:
                upper, lower = heights[x, z0 - 1], heights[x, z1 + 1]
                heights.update({(x, z): round(lower + (upper - lower) * (z1 - z + 0.5) / (z1 - z0 + 1)) for z in range(z0, z1 + 1)})
    pools = {tuple(c) for c in zone.get('pools', ())}
    falling = {c for c in walked if kinds[c] == 'waterfall'}
    for body in _bodies(pools):      # a shut pool lies as one water, a bank under its lowest walk (else each cell took a walk's height)
        shore = [heights[n] for c in body for n in _around(c) if n in heights and n not in pools and n not in falling]
        heights.update({c: max(min(shore) - BANK, 0) if shore else 0 for c in body})
    under_rock = _lift_falls(place, zone, heights, _fall_blocks(place, width, height))
    walls = zone.get('walls')
    # outwards, a ring at a time: first from the walked cells through the shut ones, then from the water what no walk reaches (a rock in the sea)
    dead = _dead_ends(place, zone, walked, wet)
    for c in dead:      # they take the height of the mass they lie in
        heights.pop(c, None)
    heights.update(_under_banks(place, width, height, rows, heights))
    behind = _behind_faces(place, width, height, rows, heights)
    heights.update(behind)
    for ring, reaches in ((set(heights) - wet - pools, lambda c: not (walls and walls[c[1]][c[0]] == 'w')), (None, lambda c: True)):
        ring = set(heights) if ring is None else ring
        while ring:
            found = {}
            for a in ring:
                for c in _around(a):
                    if 0 <= c[0] < width and 0 <= c[1] < height and c not in heights and reaches(c):
                        found[c] = max(found.get(c, 0), heights[a])
            heights.update(found)
            ring = set(found)
    if walls and zone.get('kind') in ('town', 'route'):
        _lawn_pits(rows, walls, heights)
    heights.update(_east_corners(place, width, height, rows, heights))
    # FireRed's rock stair runs on past a way out that nobody walks on beyond: a shut stair cell is a flight, never rock (BUG-5e1a7bc7)
    lying = {(x, z) for x, z in every if rows[z][x] == '#' and place['behaviors'][z * width + x] == MB_ROCK_STAIRS}
    shut_walls = zone.get('walls') or ([''.join('r' if c == '#' else ' ' for c in row) for row in rows] if zone.get('kind') == 'cave' else None)
    if shut_walls:
        shut_walls = [''.join(' ' if (x, z) in lying else c for x, c in enumerate(row)) for z, row in enumerate(shut_walls)]
    heights.update(_lying_heights(rows, shut_walls, lying, heights, dead))
    shut = []
    for block in under_rock:      # water out of the rock: its own cells carry the slope, up from what it lands on
        z1 = max(z for _, z in block)
        below = [heights[x, z1 + 1] for x, _ in block if (x, z1 + 1) in heights]
        low = min(below) if below else 0
        heights.update({(x, z): round(low + OPEN_STEP * (z1 - z + 0.5)) for x, z in block})
        shut += [(x, z) for x, z in block if rows[z][x] == '#']
    bath = sorted((c for c in walked if place['behaviors'][c[1] * width + c[0]] == MB_HOT_SPRINGS), key=lambda c: (c[1], c[0]))
    heights.update({c: heights.get(c, 0) - BATH for c in bath})
    # a pond walked through is sunk the same way; its water lies over its own floor, so under the lawn (BUG-5e1a7bba)
    heights.update({c: heights.get(c, 0) - PUDDLE_DEPTH for c in walked if place['behaviors'][c[1] * width + c[0]] == MB_PUDDLE})
    plain = PLAIN.get(zone.get('kind'), 'ground')
    letters = [[' ' if rows[z][x] == '#' else LETTERS[kinds.get((x, z), plain)] for x in range(width)] for z in range(height)]
    for x, z in lying:
        letters[z][x] = LETTERS['stairs']
    used = {c for row in letters for c in row} - {' '}
    out = {'floor': [''.join(row) for row in letters], 'floor_kinds': {letter: kind for kind, letter in LETTERS.items() if letter in used},
           'heights': [[heights.get((x, z), 0) for x in range(width)] for z in range(height)]}
    if behind:      # the rock's field takes a face from its neighbours; these keep the upper ground's height (made_ground.rock_field)
        out['upper'] = [list(c) for c in sorted(behind, key=lambda c: (c[1], c[0]))]
    if shut:
        out['fall_shut'] = [list(c) for c in sorted(shut, key=lambda c: (c[1], c[0]))]
    if bath:
        out['bath'] = [list(c) for c in bath]
    lying_plates, hung_plates = _plates(place, zone, walked)
    for tileset in place.get('tilesets') or ():
        if tileset in WALL_POOLS:
            west, east = WALL_POOLS[tileset]
            tile = lambda x, z: place['cells'][z * width + x] & METATILE
            if pools_at := [[x, z] for z in range(height) for x in range(width - 1) if tile(x, z) == west and tile(x + 1, z) == east]:
                out['wall_pools'] = pools_at
    if lying_plates:
        out['slabs'] = lying_plates
    if hung_plates:
        out['wall_slabs'] = hung_plates
    if worn:
        out['worn_patches'] = worn
    if rocks:
        out['searocks'] = [list(c) for c in sorted(rocks, key=lambda c: (c[1], c[0]))]
    kept_by = place.get('tilesets') or ()
    slants = []
    for x, z in every:
        tile = place['cells'][z * width + x] & METATILE
        second = int(tile >= 640)
        if rows[z][x] == '#' and len(kept_by) > second and (side := SLANTS.get(kept_by[second], {}).get(tile)):
            slants.append([x, z, side])
    if slants:
        out['slants'] = slants
    # a wall's line slants only where two or more cut corners stand in a stair; a single one is a mass's corner and stays square
    drawn, stone, sets = {}, out.get('walls') or zone.get('walls'), place.get('tilesets') or ()
    for x, z in every:
        tile = place['cells'][z * width + x] & METATILE
        second = int(tile >= 640)
        if rows[z][x] == '#' and (not stone or stone[z][x] == 'r') and len(sets) > second and (side := CUTS.get(sets[second], {}).get(tile)):
            drawn[x, z] = side
    if cuts := [[x, z, s] for (x, z), s in drawn.items() if drawn.get((x + s, z - 1)) == s or drawn.get((x - s, z + 1)) == s]:
        out['cuts'] = cuts
    banded = [[' '] * width for _ in range(height)]
    for x, z in every:
        tile = place['cells'][z * width + x] & METATILE
        second = int(tile >= 640)
        if rows[z][x] == '#' and (not stone or stone[z][x] == 'r') and len(sets) > second and (side := BANDS.get(sets[second], {}).get(tile)):
            banded[z][x] = side
    if any(c != ' ' for row in banded for c in row):
        out['band_faces'] = [''.join(row) for row in banded]
    if zone.get('kind') == 'cave' and not zone.get('walls'):
        plated = {(x + i, z) for x, z, wide in lying_plates for i in range(wide)}
        out['walls'] = [''.join('r' if c == '#' and (x, z) not in plated else ' ' for x, c in enumerate(row)) for z, row in enumerate(rows)]
    if lying and (walls := out.get('walls') or zone.get('walls')):
        out['walls'] = [''.join(' ' if (x, z) in lying else c for x, c in enumerate(row)) for z, row in enumerate(walls)]
    if ways := _shut_ways(place, zone):
        out['shut_ways'] = ways
    if fronts := _fronts(place, zone):
        out['fronts'] = fronts
    tiles = place.get('tiles') or ()
    if flowers := [[x, z] for z, row in enumerate(tiles[:height]) for x, c in enumerate(row[:width]) if c == 'f' and (x, z) in walked]:
        out['flowers'] = flowers      # FireRed's flower beds (R15): Let's Go's own flowers stand on them
    return out


def _fronts(place, zone):
    """[[x, z, 'temple', [the pillar cells beside it in its row]]] for each door with no arrow that FireRed draws as a brick temple's
    (Tanoby's seven, BUG-5e1a7c0b): make_zone stands that front there and no gatehouse."""
    width, out = zone['width'], []
    for name, front in TEMPLE.items():
        if name not in place.get('tilesets', ()):
            continue
        tile = lambda x, z: place['cells'][z * width + x] & 0x3FF
        for door in zone.get('doors', []):
            for x, z in [] if door.get('dir') else door.get('cells', [])[:1]:
                if tile(x, z) in front['door']:
                    out.append([x, z, 'temple', [[x + a, z] for a in (-1, 1) if 0 <= x + a < width and tile(x + a, z) in front['pillar']]])
    return out


def _shut_ways(place, zone):
    """[[x, z, 'rock' | 'door']] for each door of `zone` with no arrow whose cell FireRed lets nobody into as it stands (behaviour 0): 'rock'
    where it is drawn as a cell beside it in its row, else 'door', a drawing of its own. A script lays the hole there, or opens the door."""
    width, out = zone['width'], []
    tile = lambda x, z: place['cells'][z * width + x] & 0x3FF
    for door in zone.get('doors', []):
        for x, z in [] if door.get('dir') else door.get('cells', [])[:1]:
            if place['behaviors'][z * width + x] == 0:
                out.append([x, z, 'rock' if any(tile(x, z) == tile(x + a, z) for a in (-1, 1) if 0 <= x + a < width) else 'door'])
    return out


def applied(place, zone):
    """`zone` with its table: the keys of `table`, and its spots standing at their cell's height."""
    got = dict(zone, **table(place, zone))
    got['spots'] = [dict(s, at=[s['at'][0], got['heights'][s['cell'][1]][s['cell'][0]] / 100, s['at'][2]]) for s in zone.get('spots', [])]
    return got


SEAM = {'north': (0, -1), 'south': (0, 1), 'west': (-1, 0), 'east': (1, 0)}


def _lifted(zone, seeds, by):
    """`zone` with the land joined to `seeds` (side by side, shut cells too, not across water) `by` hundredths higher, its closed pools and
    the spots on it with it; water that reaches the zone's edge stays."""
    rows = zone['cells']
    inside = lambda x, z: 0 <= z < len(rows) and 0 <= x < len(rows[z])

    def joined(start, take):
        got, todo = set(start), list(start)
        while todo:
            for x, z in _around(todo.pop()):
                if inside(x, z) and (x, z) not in got and take(x, z):
                    got.add((x, z))
                    todo.append((x, z))
        return got
    # a rock in the water lies at its water's own level, a bank under any land (BUG-5e1a7c4f): no land, though it touches the cliff
    water = {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == '~'}
    afloat = lambda x, z: rows[z][x] == '#' and any(inside(a, b) and (a, b) in water and zone['heights'][b][a] == zone['heights'][z][x]
                                                   for a, b in _around((x, z)))
    rocks = {(x, z) for z, row in enumerate(rows) for x in range(len(row)) if afloat(x, z)}
    rocks |= joined(rocks, lambda x, z: rows[z][x] == '#' and zone['heights'][z][x] in {zone['heights'][b][a] for a, b in _around((x, z)) if (a, b) in rocks})
    water |= rocks
    land = joined(seeds, lambda x, z: rows[z][x] not in ' ~' and (x, z) not in rocks)
    up, seen = set(land), set()
    for cell in (n for c in land for n in _around(c) if inside(*n) and rows[n[1]][n[0]] == '~'):
        if cell not in seen:
            pool = joined([cell], lambda x, z: rows[z][x] == '~')
            seen |= pool
            if not any(x in (0, len(rows[z]) - 1) or z in (0, len(rows) - 1) for x, z in pool):
                up |= pool
    heights = [[h + by if (x, z) in up else h for x, h in enumerate(row)] for z, row in enumerate(zone['heights'])]
    spots = [dict(s, at=[s['at'][0], heights[s['cell'][1]][s['cell'][0]] / 100, s['at'][2]]) if tuple(s['cell']) in up else s for s in zone.get('spots', [])]
    return dict(zone, heights=heights, spots=spots)


def levelled(zones):
    """Where walked cells of two of `zones` ({name: zone file}) face each other across a join at different heights, the lower place's land at
    that seam is lifted by the difference most of those cells have, so a walk crosses level. Changes `zones`; -> the names lifted."""
    walked = lambda z, x, y: 0 <= y < len(z['cells']) and 0 <= x < len(z['cells'][y]) and z['cells'][y][x] in '.^v<>'
    out = set()
    for _ in range(len(zones)):      # a chain settles: a place lifted is read again by the ones joined to it
        moved = False
        for name in sorted(zones):
            for join in zones[name].get('joins', []):
                other = zones.get(join.get('to'))
                if not other or join.get('side') not in SEAM:
                    continue
                zone, (dx, dy), (ox, oy) = zones[name], SEAM[join['side']], join['offset']
                seam = {(x, y): other['heights'][y + dy - oy][x + dx - ox] - zone['heights'][y][x]
                        for y, row in enumerate(zone['cells']) for x in range(len(row))
                        if walked(zone, x, y) and not (0 <= y + dy < len(zone['cells']) and 0 <= x + dx < len(row)) and walked(other, x + dx - ox, y + dy - oy)}
                if not seam:
                    continue
                differ = list(seam.values())
                by = max(sorted(set(differ)), key=differ.count)
                if by > 0:
                    zones[name] = _lifted(zone, [c for c, d in seam.items() if d == by], by)
                    out.add(name)
                    moved = True
        if not moved:
            break
    return out
