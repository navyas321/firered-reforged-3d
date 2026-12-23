"""SV-1 to SV-7 (design/SEVII-look-by-rule.md): the Sevii Islands' outdoor and cave maps, which Let's Go has no model of, made
from a Let's Go donor model chosen by FireRed's own data. This module decides, from a map of world.json alone: whether the
Sevii rules make it (SV-1), its donor (SV-2), whether it has sky (SV-7) and how each of its warp cells is drawn (SV-6).
Pure Python: no game file is read here.
"""
import collections
import math
import os
import re
import statistics

import cave_marks
import hole_outline

# SV-1: FireRed's own list of the Sevii map sections (pret/pokefirered src/region_map.c:527, sSeviiMapsecs: the three Sevii region
# maps). A map is a Sevii map when its region_section is one of them: 151 maps, 55 of them rooms.
SEVII_MAPSECS = frozenset((
    'MAPSEC_ONE_ISLAND', 'MAPSEC_TWO_ISLAND', 'MAPSEC_THREE_ISLAND', 'MAPSEC_KINDLE_ROAD', 'MAPSEC_TREASURE_BEACH',
    'MAPSEC_CAPE_BRINK', 'MAPSEC_BOND_BRIDGE', 'MAPSEC_THREE_ISLE_PORT', 'MAPSEC_MT_EMBER', 'MAPSEC_BERRY_FOREST',
    'MAPSEC_THREE_ISLE_PATH', 'MAPSEC_EMBER_SPA',
    'MAPSEC_FOUR_ISLAND', 'MAPSEC_FIVE_ISLAND', 'MAPSEC_SEVII_ISLE_6', 'MAPSEC_SEVII_ISLE_7', 'MAPSEC_SEVII_ISLE_8',
    'MAPSEC_SEVII_ISLE_9', 'MAPSEC_RESORT_GORGEOUS', 'MAPSEC_WATER_LABYRINTH', 'MAPSEC_FIVE_ISLE_MEADOW',
    'MAPSEC_MEMORIAL_PILLAR', 'MAPSEC_NAVEL_ROCK', 'MAPSEC_ICEFALL_CAVE', 'MAPSEC_ROCKET_WAREHOUSE', 'MAPSEC_LOST_CAVE',
    'MAPSEC_SEVEN_ISLAND', 'MAPSEC_SIX_ISLAND', 'MAPSEC_OUTCAST_ISLAND', 'MAPSEC_GREEN_PATH', 'MAPSEC_WATER_PATH',
    'MAPSEC_RUIN_VALLEY', 'MAPSEC_TRAINER_TOWER', 'MAPSEC_CANYON_ENTRANCE', 'MAPSEC_SEVAULT_CANYON', 'MAPSEC_TANOBY_RUINS',
    'MAPSEC_SEVII_ISLE_22', 'MAPSEC_SEVII_ISLE_23', 'MAPSEC_SEVII_ISLE_24', 'MAPSEC_TRAINER_TOWER_2', 'MAPSEC_DOTTED_HOLE',
    'MAPSEC_PATTERN_BUSH', 'MAPSEC_ALTERING_CAVE', 'MAPSEC_TANOBY_CHAMBERS', 'MAPSEC_TANOBY_KEY', 'MAPSEC_BIRTH_ISLAND',
    'MAPSEC_MONEAN_CHAMBER', 'MAPSEC_LIPTOO_CHAMBER', 'MAPSEC_WEEPTH_CHAMBER', 'MAPSEC_DILFORD_CHAMBER',
    'MAPSEC_SCUFIB_CHAMBER', 'MAPSEC_RIXY_CHAMBER', 'MAPSEC_VIAPOIS_CHAMBER',
))

# SV-2: the donor of a map by its secondary tileset and map type, the first row that matches (`None` matches any type).
# (area, model) in Let's Go's bin/archive/field.
CAVE_TYPES = ('MAP_TYPE_UNDERGROUND',)
DONORS = (
    (('secondary/sevii_islands_123', 'secondary/sevii_islands_45', 'secondary/sevii_islands_67'), None, ('area02', 'town009_00')),
    (('secondary/berry_forest', 'secondary/viridian_forest'), None, ('forest', 'forest001_00')),
    (('secondary/mt_ember',), None, ('r023d01', 'r023d0101_00')),
    (('secondary/cave', 'secondary/rock_tunnel', 'secondary/tanoby_ruins'), None, ('r010d01', 'r010d0101_00')),
    (('secondary/navel_rock',), None, ('t004d01', 't004d0101_00')),
    (('secondary/seafoam_islands',), CAVE_TYPES, ('r020d01', 'r020d0101_00')),
    (('secondary/digletts_cave',), None, ('r011d01', 'r011d0101_00')),
)

# SV-2: a map whose tileset's donor lacks what the map needs is given its donor here, by the map's id (data, with the reason;
# never searched). Every other map takes its DONORS row, and a donor that lacks a piece still stops the import (SV-6).
DONORS_BY_MAP = {
    # Tanoby Key (digletts_cave tileset) has a way out at [7, 14]. The tileset's donor, Diglett's Cave B1F r011d0101_00, has no
    # light card; the entrance room r011d0102_00 has the same cave look and is lit at its way out.
    'tanoby_key': ('r011d01', 'r011d0102_00'),
    # BUG-273812b1 (D-1136): Seafoam B4F and Cerulean Cave B1F have no row (D-899, D-1010: Let's Go redrew both floors, so its floor would not match
    # the cells one walks), and are made by the Sevii caves' rule on FireRed's layout. Their donor is the model of their own cave's sibling floor, so
    # they wear what the rest of their cave wears: Seafoam B3F's (the row above B4F) and Cerulean Cave 1F's.
    'seafoam_islands_b4f': ('r020d01', 'r020d0104_1_00'),
    'cerulean_cave_b1f': ('t004d01', 't004d0101_00'),
}

# SV-8: a Sevii island map lies on its donor area's sea, except a map named here, which lies on the sea this row names (data, never
# searched: a map its sea covers nowhere stops the import). A map of the table (one with a model of its own) that is named here has no
# sea in its own model and lies on the row's sea the same way (`import_letsgo_field.laid_sea`). map id: (area, sea file), with the reason.
SEAS = {
    # Route 19 is the sea south of Fuchsia: Let's Go's road019_00 draws no sea (its materials are flowers, trees and stems) and the
    # sea of that route is area02's sea_00, the sheet Route 20 is drawn on. At Route 19's own root that sheet leaves 4 of the map's 1188
    # water cells uncovered, so the map is laid on it where the sea covers every water cell (the search, no root is typed).
    'route19': ('area02', 'sea_00'),
    # area02's sea_00 (the islands' donor area) covers Kindle Road (24 x 140 cells, 1393 of them water) nowhere; the only seas that
    # cover it are area05's and area08's sea_00; area05 picked. Its donor stays area02's town009_00: area05's models have no sand
    # picture, and Kindle Road has 343 sand cells.
    'kindle_road': ('area05', 'sea_00'),
    # The forest donor's area (bin/archive/field/forest) holds no sea. Berry Forest lies on Three Island as Bond Bridge does, and the islands' own
    # donor area's sea, area02's sea_00, covers its 93 water cells. Pattern Bush has no water.
    'berry_forest': ('area02', 'sea_00'),
}

# SV-7: the secondary tilesets drawn under the open sky (the map type does not decide: Mt. Ember's summit is UNDERGROUND on one).
SKY_TILESETS = ('secondary/sevii_islands_123', 'secondary/sevii_islands_45', 'secondary/sevii_islands_67',
                'secondary/berry_forest', 'secondary/viridian_forest')
# SV-B: the islands' own outdoor tilesets, in the design's order (One to Three, Four and Five, Six and Seven).
ISLAND_TILESETS = ('secondary/sevii_islands_123', 'secondary/sevii_islands_45', 'secondary/sevii_islands_67',
                   'secondary/berry_forest', 'secondary/viridian_forest')       # the two forests last (the design's SV-C): Berry Forest, and Pattern Bush on the Viridian Forest tileset

# include/constants/metatile_behaviors.h:72-78 (MB_CAVE_DOOR 72, MB_LADDER 73, the arrow warps 74-77, MB_FALL_WARP 78)
MB_CAVE_DOOR, MB_LADDER, MB_FALL_WARP = 0x60, 0x61, 0x66
ARROW_SIDES = {0x62: (1, 0), 0x63: (-1, 0), 0x64: (0, -1), 0x65: (0, 1)}   # MB_EAST/WEST/NORTH/SOUTH_ARROW_WARP: the side one walks out by


class SeviiError(Exception):
    """A map the rules cannot make: the import stops and names it (SV-2)."""


def is_sevii(fm):
    """SV-1: whether the Sevii rules make this map: a Sevii map section, not a room (rooms are `rooms-sevii-by-rule`'s)."""
    return fm.get('region_section') in SEVII_MAPSECS and not fm.get('indoor')


def secondary(fm):
    t = fm.get('tilesets') or []
    return t[1] if len(t) > 1 else None


def donor(fm):
    """SV-2: the (area, model) the map takes its look from: its DONORS_BY_MAP row, else the first DONORS row naming its secondary
    tileset and map type. A map no row matches stops the import (SeviiError, naming the map and its tileset)."""
    if fm.get('id') in DONORS_BY_MAP:
        return DONORS_BY_MAP[fm['id']]
    tileset, kind = secondary(fm), fm.get('map_type')
    for tilesets, types, model in DONORS:
        if tileset in tilesets and (types is None or kind in types):
            return model
    raise SeviiError(f"{fm.get('id')}: no Let's Go donor for tileset {tileset} ({kind}): add a row to stand_in.DONORS")


def has_sky(fm):
    """SV-7: an outdoor tileset has sky and the outdoor light; any other is a cave's (MC-7's light, no sky)."""
    return secondary(fm) in SKY_TILESETS


def warp_looks(fm):
    """SV-6: how each warp cell is drawn, by its FireRed behaviour: {(x, z): (look, side)}.
    'ladder' (MB_LADDER: the donor's ladder part on the cell, MC-3); 'arrow' (an arrow warp: the wall is left open on `side`,
    the side one walks out by, with the exit glow facing out); 'hole' (MB_FALL_WARP: a hole in the floor, MC-2's look);
    'mouth' (MB_CAVE_DOOR under the sky: a cave mouth placed as a building of kind cave); 'opening' (MB_CAVE_DOOR in a cave:
    an opening in the wall run with the exit glow); 'entry' (any other warp: a way in placed by the Kanto entry rules,
    `world_fit` entries and `place_building`). `side` is None but for an arrow."""
    w = len(fm['tiles'][0])
    behaviours = fm.get('behaviors') or []
    if len(behaviours) != w * len(fm['tiles']):
        raise SeviiError(f"{fm.get('id')}: {len(behaviours)} metatile behaviours for {w * len(fm['tiles'])} cells (world.json): its warps cannot be read")
    out = {}
    for wp in fm.get('warps', []):
        x, z = wp['at']
        b = behaviours[z * w + x]
        if b == MB_LADDER:
            out[(x, z)] = ('ladder', None)
        elif b in ARROW_SIDES:
            out[(x, z)] = ('arrow', ARROW_SIDES[b])
        elif b == MB_FALL_WARP:
            out[(x, z)] = ('hole', None)
        elif b == MB_CAVE_DOOR:
            out[(x, z)] = ('mouth' if has_sky(fm) else 'opening', None)
        else:
            out[(x, z)] = ('entry', None)
    return out


def opened(fm, warps):
    """SV-6: the blocked cells a warp leaves open, {cell: side}, `side` the way out (dx, dz): an arrow warp's neighbour on the
    side one walks out by; a cave door's neighbour opposite the one side one walks in from (FireRed draws a cave's door as a
    notch in its wall: blocked on three sides). Such a cell is drawn as floor with no wall, so the wall runs round it stand on
    either side of the way out. A cave door that is not a notch (not exactly one side open) stops the import (SeviiError).
    A neighbour off the map, or not blocked, is no wall to open."""
    t = fm['tiles']
    h, w = len(t), len(t[0])
    blocked = lambda x, z: not (0 <= x < w and 0 <= z < h) or t[z][x] == 'X'
    out = {}
    for (x, z), (look, side) in sorted(warps.items()):
        if look == 'opening':
            ins = [(dx, dz) for dx, dz in ((0, -1), (1, 0), (0, 1), (-1, 0)) if not blocked(x + dx, z + dz)]
            if len(ins) != 1:
                raise SeviiError(f"{fm.get('id')}: the cave door at {[x, z]} is open on {len(ins)} sides, not a notch in a wall")
            side = (-ins[0][0], -ins[0][1])
        elif look != 'arrow':
            continue
        cx, cz = x + side[0], z + side[1]
        if 0 <= cx < w and 0 <= cz < h and t[cz][cx] == 'X':
            out[(cx, cz)] = side
    return out


FIRST_LAYOUT = 'first'      # SV-10: the name a scene of a map's first layout carries (models.rs Scenery::off_layout reads the same word)


def layouts(fm):
    """SV-10: the layouts a Sevii cave is made in: [(name, map)]: its first ('first', the map itself), then each second layout FireRed's
    own scripts switch it to (world.json alt_layouts: setmaplayoutindex) whose tile letters are not the first's, as a map of its own with
    that layout's cells, behaviours and letters. The Dunsparce Tunnel's dug-out tunnel (ON_TRANSITION, once the National Pokedex is on) is
    the one: drawn in its first layout's walls, the tunnel one walks through was rock, and the prospector stood on it (BUG-00251ba5)."""
    out = [(FIRST_LAYOUT, fm)]
    for alt in fm.get('alt_layouts') or []:
        if alt['tiles'] != fm['tiles']:
            out.append((alt['name'], dict(fm, tiles=alt['tiles'], cells=alt['cells'], behaviors=alt['behaviors'], terrains=alt.get('terrains', fm.get('terrains')))))
    return out


# SV-11: the behaviours FireRed draws a cave's water with beside its water tiles (include/constants/metatile_behaviors.h:18, 34).
MB_WATERFALL, MB_HOT_SPRINGS = 0x13, 0x28
MB_CURRENTS = range(0x50, 0x54)     # the four sea currents (MB_EASTWARD_CURRENT .. MB_SOUTHWARD_CURRENT): water FireRed draws on a floor tile (Seafoam B4F, D-1136)
POND_RIM = 0.12      # a pond lies one rim under the lowest ground beside it (area_rules.ponds, S-17)


# sevii-cave-things (BUG-a8589920): the blocked cave cells FireRed draws as a rock or a rubble pile, read from the tiles of every made cave. Such a cell is floor
# with a rock of that size on it, never a piece of the wall, whatever stands beside it.
_ICE_BOULDERS = (642, 643, 831, 836, 839, 847, 860, 862, 863, 866, 867, 880, 881, 882, 883)
BOULDERS = {'secondary/cave': (642,), 'secondary/mt_ember': (642, 671, 679), 'secondary/sevii_islands_123': (855,), 'secondary/navel_rock': (642, 688),
            'secondary/digletts_cave': (695,), 'secondary/seafoam_islands': _ICE_BOULDERS}
RUBBLE = {'secondary/mt_ember': (643,), 'secondary/navel_rock': (643,), 'secondary/rock_tunnel': (643,)}


def rock_thing(fm, x, z):
    """'boulder', 'rubble' or None for a blocked cell, by FireRed's tile."""
    if fm['tiles'][z][x] != 'X':
        return None
    metatile = fm['cells'][z * len(fm['tiles'][0]) + x] & 0x3ff
    tilesets = fm.get('tilesets') or []
    index = 0 if metatile < 640 else 1
    name = tilesets[index] if len(tilesets) > index else None
    return 'boulder' if metatile in BOULDERS.get(name, ()) else 'rubble' if metatile in RUBBLE.get(name, ()) else None


# FireRed's sand or earth patch on a walked cave floor, by tile, for the two made caves that draw one. By map, not by tile set: the same tile numbers
# are the plain floor of Rock Tunnel and Diglett's entrances.
PATCHES = {'altering_cave': (755, 756, 757, 760, 761, 763, 764, 765, 768, 771, 772, 773),
           'tanoby_key': (647, 702, 703, 706, 763, 765, 768, 769, 772)}
# cave-floor-marks: the pale square and ring floors of the Dotted Hole and Ruby Path and Lost Cave's yellow sand, the same numbers in three tile sets
PATCH_TILES = frozenset((755, 756, 757, 760, 761, 763, 764, 765, 768, 769, 771, 772, 773))
PATCH_SETS = ('secondary/navel_rock', 'secondary/mt_ember', 'secondary/cave')
PATCH_MIDDLE = 764       # the tile of such a patch that is all patch: its colour is the patch's


def floor_patch(fm, x, z):
    """Whether the walked cell is a floor patch: one of the maps of PATCHES, or a patch tile of a tile set of PATCH_SETS where such tiles are the smaller part of
    the floor (a patch is laid on a floor; where they cover most of it they are the floor)."""
    w = len(fm['tiles'][0])
    metatile = fm['cells'][z * w + x] & 0x3ff
    if fm['tiles'][z][x] == 'X' or metatile < 640:
        return False
    if metatile in PATCHES.get(fm.get('id'), ()):
        return True
    # a Sevii cave: Mt. Moon and Victory Road draw these numbers too, and their floors are Let's Go's own
    if fm.get('id') in PATCHES or not is_sevii(fm) or metatile not in PATCH_TILES or (fm.get('tilesets') or [None, None])[1] not in PATCH_SETS:
        return False
    walked = [fm['cells'][j * w + i] & 0x3ff for j, row in enumerate(fm['tiles']) for i, ch in enumerate(row) if ch != 'X']
    return 2 * sum(m in PATCH_TILES for m in walked) < len(walked)


def made_rock(fm, x, z):
    """The stone a made cave stands on a blocked cell: FireRed's braille plate, its boulder or rubble, or a boulder for a rock that stands free (no blocked cell
    beside it), or None."""
    if fm['tiles'][z][x] == 'X' and (x, z) in cave_marks.braille_cells(fm):
        return 'plate'
    free = fm.get('lone_rocks') and fm['tiles'][z][x] == 'X' and all(
        0 <= z + dz < len(fm['tiles']) and 0 <= x + dx < len(fm['tiles'][0]) and fm['tiles'][z + dz][x + dx] != 'X' for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)))
    return rock_thing(fm, x, z) or ('boulder' if free else None)


def made_wall(fm, open_, water, x, z):
    """Whether a made cave's wall stands on the cell: blocked, no way out, no water and no rock of its own."""
    return fm['tiles'][z][x] == 'X' and (x, z) not in open_ and (x, z) not in water and made_rock(fm, x, z) is None


def cave_water(fm):
    """SV-11: the cells of a cave FireRed draws water on: area_rules.cave_water (one definition for every cave, CAVE-FALLS-STAIRS part W)."""
    import area_rules
    try:
        return area_rules.cave_water(fm)
    except ValueError as e:
        raise SeviiError(str(e))


def cave_ponds(fm, ground, water):
    """SV-11: the cave's water cells (`water`, cave_water) as ponds, area_rules.ponds' rule over any cells: each group of them side by side is
    one pond, its level one rim under the lowest ground (`ground(x, z)`) of the cells beside it that are not water (its banks, the floor
    and the walls round it; its own lowest ground when it has none): [{set, level}]. The importer lowers the ground under each pond half
    a unit under its level (its bed), so one wades into a hot spring and its banks are the faces round the bed."""
    import area_rules
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    out = []
    for group in sorted(area_rules.patches(water), key=min):
        banks = {(x + dx, z + dz) for x, z in group for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1))
                 if 0 <= x + dx < w and 0 <= z + dz < h and (x + dx, z + dz) not in group}
        low = min(ground(*c) for c in (banks or group))
        out.append(dict(set=group, level=round(low - POND_RIM, 3)))
    return out


def usual_thing(things):
    """SV-6: the donor's usual piece among `things` (area_rules.things of one kind): the shape most of them share (their
    triangle count, and their size rounded to a tenth of a tile), the first by its parts' keys among those. None for none."""
    def shape(t):
        x0, x1, z0, z1 = t['bbox']
        ys = [v[1] for p in t['parts'] for _, tri in p['tris'] for v in tri]
        return (sum(len(p['tris']) for p in t['parts']), round(x1 - x0, 1), round(z1 - z0, 1), round(max(ys) - min(ys), 1))
    if not things:
        return None
    count = {}
    for t in things:
        count[shape(t)] = count.get(shape(t), 0) + 1
    best = max(count.values())
    return min((t for t in things if count[shape(t)] == best), key=lambda t: sorted(p['key'] for p in t['parts']))


def yaw_across(thing, side):
    """SV-6: the turn (radians about the vertical) that stands a flat piece (a ladder, a light card) across `side` (dx, dz):
    its wide run square to the way one goes. A piece whose run along x is the longer one is across a north or south side."""
    x0, x1, z0, z1 = thing['bbox']
    along_x = (x1 - x0) >= (z1 - z0)
    across_x = side[0] == 0
    return 0.0 if along_x == across_x else math.pi / 2


def turned_root(thing, yaw):
    """SV-6: the root (tx, tz) in tiles that, with gf2glb.convert's `place` turning the model by `yaw` inside it, stands the
    middle of `thing` (its box's middle, in the model's tiles) at the origin: the turned middle, moved back."""
    x0, x1, z0, z1 = thing['bbox']
    cx, cz = (x0 + x1) / 2, (z0 + z1) / 2
    c, s = math.cos(yaw), math.sin(yaw)
    return -(cx * c + cz * s), -(-cx * s + cz * c)


# SV-3 outdoors: the class of ground a cell one walks on shows, by FireRed's own data (import_world's tile letters and the
# metatile behaviours of include/constants/metatile_behaviors.h: MB_TALL_GRASS 6, MB_MOUNTAIN_TOP 12, MB_SHALLOW_WATER 21, MB_SAND 28,
# MB_ROCK_STAIRS 36), and the Let's Go picture each class wears: the picture of
# the donor whose name the class's pattern takes and that lies on the most up-facing area of the donor's faces. A picture is
# Let's Go's common one (_com) or its area's own (_area02: Cinnabar's cliff tops wear cliff02_area02, none a _com cliff).
MB_TALL_GRASS, MB_MOUNTAIN_TOP, MB_SHALLOW_WATER, MB_SAND, MB_ROCK_STAIRS = 0x02, 0x0C, 0x17, 0x21, 0x2A
CLASS_PICTURES = (('grass', r'^grass\d+_(com|area\d+)$'), ('path', r'^soil\d+_(com|area\d+)$'), ('sand', r'^sand\d+_(com|area\d+)$'),
                  ('rock', r'^(cliff|rock)\d+_(com|area\d+)$'),
                  ('plank', r'^roadbrige01_(com|area\d+)$'))
GROUND_CLASSES = ('grass', 'path', 'sand', 'rock')      # the land's own classes; a pier's 'plank' (PIER_GROUND) is beside them
PIER_CLASSES = ('plank',)
PLANK_RATE = 0.5       # plank_picture lies over two tiles
# SV-3: a class the islands' donor (area02/town009_00) wears on no face takes its picture, and the rate it is laid at, from the
# model named here (data, with the reason; never searched). Any other class the donor lacks stops the import.
CLASS_DONORS = {
    # Cinnabar (town009_00) has no part in a sand picture (its pack holds sand01_com, worn by no face, so it has no rate); 19 of the
    # 28 islands have sand cells. Route 20's beach (road020_00, area02 as Cinnabar) shows sand01_com lying flat (230 units flat against 47 steep on the made files' faces;
    # Route 21's, the donor before, shows more of it steep than flat: 51 against 72, which the flat-only rule refuses).
    'sand': ('area02', 'road020_00'),
    # BUG-305f1886: Cinnabar shows a rock picture (cliff02_area02) only on cliff sides and cliff tops that wear grass, never lying flat; a class's picture must be flat
    # on its donor, so rock takes Pallet Town's (town001_00, same area02 pack), whose rock01_com lies flat on 13180 units of the made files' faces and stands on none steep
    # (Route 21's rock01_com is mostly steep: 52 flat against 189). A donor with no flat rock stops the import, naming the map.
    'rock': ('area02', 'town001_00'),
    # Q3 (decided 12-21): FireRed's paths are yellow; Cinnabar's own soil (soil01_area02) is dark brown. Route 22 (road022_00, the same area02 pack) shows the light
    # soil01_com lying flat (2732 flat against 29 steep on the made files' faces; Pallet's own soil is not drawn flat), so the islands' paths take it at its rate.
    'path': ('area02', 'road022_00'),
    # BUG-fa7eb05c: the harbours' piers and Bond Bridge are planks; Let's Go's plank picture is the one Vermilion's quay (town006_00) lies flat.
    'plank': ('area09', 'town006_00'),
}

# BUG-fa7eb05c: the metatiles FireRed draws its plank piers and bridges with, by tileset (numbers as in world.json's cells), read by eye from
# FireRed's own tiles (pokefirered data/tilesets/*/metatiles.bin): no behaviour of theirs says a plank, so they wore the lawn.
PIER_GROUND = {
    'primary/general': frozenset((445, 446, 447, 453, 454, 455)),
    'secondary/sevii_islands_123': frozenset((692, 693, 694)),
    'secondary/sevii_islands_45': frozenset((760, 761, 762)),
    'secondary/sevii_islands_67': frozenset((739, 740, 741)),
}


def spring_rim_picture(dst):
    """The hot spring's rim: FireRed's red-brown stone as a small square picture, a darker joint between the stones."""
    from PIL import Image
    out = Image.new('RGB', (64, 64), SPRING_RIM_RGB)
    joint = tuple(int(v * 0.7) for v in SPRING_RIM_RGB)
    for y in range(64):
        for x in range(64):
            if y % 32 < 2 or (x + 16 * (y // 32)) % 32 < 2:
                out.putpixel((x, y), joint)
    save_picture(out, dst)
    return dst


def save_picture(img, path):
    """gf2glb.save_picture: a derived picture, whole or not at all."""
    import gf2glb
    gf2glb.save_picture(img, path)


def put_picture(data, path):
    """A picture's own bytes (a KTX2 file out of a made glb: read it with picture_rgba) put at `path` whole or not at all."""
    import bntx
    tmp = '%s.%d.part' % (path, os.getpid())
    with open(tmp, 'wb') as f:
        f.write(data)
    bntx.put_whole(tmp, path)


def plank_picture(src, dst):
    """The plank class's picture from Let's Go's `src` (roadbrige01: planks in its upper half, other woodwork below): the upper half, twice, one over the other."""
    from PIL import Image
    im = picture_rgba(src)
    top = im.crop((0, 0, im.width, im.height // 2))
    out = Image.new('RGBA', (top.width, top.height * 2))
    out.paste(top, (0, 0))
    out.paste(top, (0, top.height))
    save_picture(out, dst)
    return dst

# SV-3: the metatiles FireRed draws its yellow ground with, the ground of its paths and its beaches: every metatile of the islands'
# tilesets whose ground (its lower layer) is at least half YELLOW, by tileset (a secondary tileset's numbers from 640, as world.json's
# cells). Worked out from FireRed's own tiles (pokefirered data/tilesets/*/metatiles.bin, tiles.png and palettes; test_stand_in's census
# works them out again from the decomp and holds this table to them), not chosen by hand. Such a cell is a path, or a beach's sand where
# its behaviour says sand. (The class came from import_world's letter 'p' before: that letter is metatiles 1 and 4 of the general tileset,
# FireRed's plain grass and its flowers, so the plain grass wore Cinnabar's soil and the yellow paths of Three Island and the Water
# Labyrinth's yellow patch wore grass, BUG-7a94a54c.)
YELLOW = (238, 230, 139)       # FireRed's sand yellow: 9 in 10 of the pixels of the islands' MB_SAND metatiles (the census)
SAND_TILES = frozenset((0xD9,))      # FireRed draws it as sand with no sand behaviour (BUG-48d7ae15: Navel Rock's ground)
# the bare rock walls of Navel Rock, Mt. Ember and Kindle Road (secondary/sevii_islands_123): FireRed draws no grass on them
BARE_ROCK = {'secondary/sevii_islands_123': frozenset((0x334, 0x335, 0x336, 0x337, 0x33C, 0x33D, 0x33E, 0x33F, 0x351, 0x353, 0x355, 0x357, 0x359, 0x35B,
                                                       0x35C, 0x35D, 0x35E, 0x36B, 0x36C, 0x370, 0x371, 0x372))}
YELLOW_GROUND = {
    'primary/general': frozenset((126, 127, 151, 152, 153, 154, 160, 162, 163, 164, 165, 166, 168, 170, 171, 172, 173, 174, 175, 188, 192,
                                  193, 200, 201, 212, 219, 220, 221, 228, 258, 259, 260, 261, 268, 269, 270, 276, 277, 278, 284, 285, 286,
                                  293, 294, 301, 302, 312, 316, 320, 324, 328, 332, 376, 377, 378, 408, 409, 410, 470, 477, 479, 486, 488,
                                  489, 490, 491, 501, 502, 517, 518, 525, 526, 528, 529, 532, 533, 534, 536, 537, 576, 577, 578, 579, 584,
                                  585, 586, 587, 592, 593, 594, 600, 602, 603, 604, 608, 609, 610, 611, 612)),
    'secondary/sevii_islands_123': frozenset((804, 805, 806, 807, 808, 809, 810, 811, 812, 813, 814, 836, 840, 841, 842, 848, 849, 850, 856,
                                              857, 858, 895, 903, 911, 916, 922, 923)),
    'secondary/sevii_islands_45': frozenset((648, 775)),
    'secondary/sevii_islands_67': frozenset((736, 738, 775, 831, 839)),
    # card sevii-berry-pattern: the forests' tilesets, worked out the same way (test_the_yellow_ground_table_is_firered_s_own_tiles holds them to the decomp)
    'secondary/berry_forest': frozenset((652, 659, 661, 668, 671)),
    'secondary/viridian_forest': frozenset((652, 659, 661, 668, 681)),
    # Kanto's outdoor tilesets, worked out the same way (test_every_outdoor_tileset_s_yellow_ground_is_firered_s_own): a wall's grass check asks every map
    'secondary/cave': frozenset(), 'secondary/cerulean_cave': frozenset(), 'secondary/digletts_cave': frozenset(), 'secondary/island_harbor': frozenset(),
    'secondary/lavender_town': frozenset(), 'secondary/mt_ember': frozenset(), 'secondary/navel_rock': frozenset(), 'secondary/pallet_town': frozenset(),
    'secondary/pewter_city': frozenset(), 'secondary/rock_tunnel': frozenset(), 'secondary/saffron_city': frozenset(),
    'secondary/seafoam_islands': frozenset(), 'secondary/viridian_city': frozenset(),
    'secondary/celadon_city': frozenset((825, 832, 833, 834, 841, 847)),
    'secondary/cerulean_city': frozenset((669, 670, 671, 679, 686, 687, 691, 692, 693, 744)),
    'secondary/cinnabar_island': frozenset((640,)),
    'secondary/fuchsia_city': frozenset((650, 670, 685, 686, 724, 725, 731, 732, 733, 739, 740, 815, 816, 817)),
    'secondary/indigo_plateau': frozenset((656, 666, 667, 674, 676, 679, 708, 709, 790, 791, 802, 803, 804)),
    'secondary/ss_anne': frozenset((938, 961)),
    'secondary/vermilion_city': frozenset((641, 647, 648, 649, 704, 705, 754, 758, 759, 768, 769)),
}


def yellow_ground(fm):
    """SV-3: the metatile numbers of the map's two tilesets that draw FireRed's yellow ground (YELLOW_GROUND). A tileset the table does
    not hold stops the import (SeviiError, naming the map and the tileset)."""
    out = set()
    for t in fm.get('tilesets') or []:
        if t not in YELLOW_GROUND:
            raise SeviiError(f"{fm.get('id')}: no yellow ground table for tileset {t}: add it to stand_in.YELLOW_GROUND (SV-3)")
        out |= YELLOW_GROUND[t]
    return out


def cell_class(fm, x, z, yellow=None):
    """SV-3: 'water' (a water tile), 'blocked' (a blocked tile: SV-4, SV-5 draw it), else the ground it shows: 'sand' (MB_SAND,
    and MB_SHALLOW_WATER, the wet sand of a beach), 'rock' (MB_MOUNTAIN_TOP, MB_ROCK_STAIRS: a mountain's bare rock), 'path'
    (any other cell FireRed draws in its yellow ground: a metatile of `yellow`, yellow_ground(fm) when not given), else 'grass'
    (FireRed's plain ground, its flowers and its tall grass)."""
    ch = fm['tiles'][z][x]
    if ch == 'W':
        return 'water'
    if ch == 'X':
        return 'blocked'
    w = len(fm['tiles'][0])
    behaviours = fm.get('behaviors') or []
    if len(behaviours) != w * len(fm['tiles']):
        raise SeviiError(f"{fm.get('id')}: {len(behaviours)} metatile behaviours for {w * len(fm['tiles'])} cells (world.json): its ground cannot be classed")
    b = behaviours[z * w + x]
    cells = fm.get('cells') or []
    if len(cells) == len(behaviours) and any(cells[z * w + x] & 0x3ff in PIER_GROUND.get(t, ()) for t in fm.get('tilesets') or []):
        return 'plank'
    if b in (MB_SAND, MB_SHALLOW_WATER) or len(cells) == len(behaviours) and cells[z * w + x] & 0x3ff in SAND_TILES and 'primary/general' in (fm.get('tilesets') or []):
        return 'sand'
    if b in (MB_MOUNTAIN_TOP, MB_ROCK_STAIRS):
        return 'rock'
    if len(cells) != len(behaviours):
        raise SeviiError(f"{fm.get('id')}: {len(cells)} metatiles for {len(behaviours)} cells (world.json): its ground cannot be classed")
    if cells[z * w + x] & 0x3ff in (yellow_ground(fm) if yellow is None else yellow):
        return 'path'
    return 'grass'


def pictures_in(material, names):
    """The donor's pictures (`names`, the stems of its picture files) a material's name is made of: Let's Go names a blended
    material by its pictures one after the other (grass01_com_soil01_com). Longest first, none inside another found."""
    out = []
    for n in sorted(names, key=len, reverse=True):
        if n in material and not any(n in o for o in out):
            out.append(n)
    return out


def shown_pictures(path):
    """{material: the name of the picture it SHOWS} of a glb: Let's Go names a material `blend|shown` (cliff02_area02_grass01_com|grass01_com: a cliff's
    top that wears grass); glb_faces keeps the part before the bar, so this is the part after it."""
    import json as _json
    import struct
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = _json.loads(b[20:20 + n])
    out = {}
    for mat in j.get('materials', []):
        name, bar, shown = mat.get('name', '').partition('|')
        if bar and shown:
            out[name] = shown
    return out


def shown_picture_of(shown, names):
    """`picture_of` for class_pictures that counts a material for the picture it shows (`shown`: shown_pictures) when that is one of the donor's pictures, else for
    the pictures its name is made of (pictures_in)."""
    def of(material):
        got = pictures_in(shown[material], names) if material in shown else []
        return got or pictures_in(material, names)
    return of


# no-flat-strip (BUG-03882d61), rule P: a class's picture that is DATA, not searched: the donor only says how many of it lie on a tile. The rock's was
# searched among the donor's flat faces, and one donor showed none but a cliff's side strip flat: brown planks on 15 to 121 cells of an island.
CLASS_PICTURE_NAMES = {'rock': 'rock01_com'}


def class_pictures(faces, picture_of, mid=None, wanted=GROUND_CLASSES):
    """SV-3: {class: (picture name, material)} for each class of `wanted`: of the donor's pictures the class's CLASS_PICTURES
    pattern takes, the one on the most up-facing area (`faces` [(material, tri)], `picture_of(material)` the material's pictures),
    with the material it lies on most (its rate is that material's). A class the donor has no picture for stops the import
    (SeviiError, naming the map and the class)."""
    area, by_material = {}, {}
    for m, t in faces:
        if _normal_y(t) < FLOOR_NORMAL:
            continue
        a = _area(t)
        for pic in picture_of(m):
            area[pic] = area.get(pic, 0.0) + a
            by_material[(pic, m)] = by_material.get((pic, m), 0.0) + a
    out = {}
    for cls, pat in CLASS_PICTURES:
        if cls not in wanted:
            continue
        pic = CLASS_PICTURE_NAMES.get(cls)
        if pic is None:
            got = [(a, p) for p, a in area.items() if re.match(pat, p)]
            if not got:
                raise SeviiError(f'{mid}: the donor has no picture of the class {cls} ({pat}) on its ground')
            pic = max(got)[1]
        out[cls] = (pic, max(((a, m) for (p, m), a in by_material.items() if p == pic), default=(0.0, None))[1])
    return out


def sea_beds(mid, fm, ground, sea_levels):
    """SV-8 with the harbour's rule R1b: a Sevii island on its donor's sea has that sea as the one water over FireRed's water cells, so
    no pond is written and each group of water cells (area_rules.ponds) is a bed at least a rim (0.12) under the sea's level
    (harbour_rules.one_water); the importer lowers the ground half a unit under each bed's level. `ground(x, z)`: FireRed's ground;
    `sea_levels`: the flat planes of the sea file laid on the map. A sea with no flat plane stops the import, naming the map."""
    import area_rules
    import harbour_rules
    if not sea_levels:
        raise SeviiError(f'{mid}: its sea has no flat plane to lay its water cells under (SV-8)')
    ponds, beds = harbour_rules.one_water(True, area_rules.ponds(fm, ground), sea_levels)
    assert not ponds, ponds        # one_water with a sea writes no pond
    return beds


POND_WATER = 0x10      # MB_POND_WATER (metatile_behaviors.h)


def island_water(mid, fm, ground, sea_levels):
    """An island's water in two: (ponds, beds). A group of water cells that touches no edge of the map and is all FireRed's pond water is a pond: it
    stands just under its own shore (area_rules.ponds), as ponds do everywhere. Laid at the sea's level it lay in a pit up to two units under
    the ground round it (BUG-5b7982dc, Berry Forest). Every other group lies under the sea (sea_beds). `beds`: what the ground goes down under,
    both kinds."""
    import area_rules
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    inland = {c for g in area_rules.ponds(fm, ground) if all(0 < x < w - 1 and 0 < z < h - 1 and fm['behaviors'][z * w + x] == POND_WATER for x, z in g['set'])
              for c in g['set']}
    ponds = area_rules.ponds(fm, ground, inland) if inland else []
    beds = [b for b in sea_beds(mid, fm, ground, sea_levels) if not b['set'] <= inland]
    return ponds, beds + ponds


def sea_offset(wet, covered):
    """SV-8: where the map lies on its donor's sea: the offset (dx, dz), in whole tiles, that puts every water cell of the map
    (`wet`, (x, z) cells) on a tile the sea's own water faces cover (`covered`, the tiles of the donor's sea file at root 0 whose
    middle is under its water). Of the offsets that cover them all, the one that puts the middle of the map's water nearest the
    middle of the sea's, the first in z then x of those as near (no root is typed). None when none covers them all: the sea is too small or holed there (the import
    stops, naming the map). A map with no water lies anywhere: (0, 0)."""
    if not wet:
        return (0, 0)
    if not covered:
        return None
    cx0, cx1 = min(c[0] for c in covered), max(c[0] for c in covered)
    cz0, cz1 = min(c[1] for c in covered), max(c[1] for c in covered)
    wx0, wx1 = min(c[0] for c in wet), max(c[0] for c in wet)
    wz0, wz1 = min(c[1] for c in wet), max(c[1] for c in wet)
    want = ((cx0 + cx1) / 2 - (wx0 + wx1) / 2, (cz0 + cz1) / 2 - (wz0 + wz1) / 2)
    best = None
    for dz in range(cz0 - wz0, cz1 - wz1 + 1):
        for dx in range(cx0 - wx0, cx1 - wx1 + 1):
            far = (dx - want[0]) ** 2 + (dz - want[1]) ** 2
            if best is not None and far >= best[0]:
                continue
            if all((x + dx, z + dz) in covered for x, z in wet):
                best = (far, (dx, dz))
    return best[1] if best else None


def class_quads(fm, ground, holes=(), eased=None):
    """SV-3: the floor quads of each ground class: {class: [quad]} (as made_faces' floor: four (x, y, z) corners on FireRed's
    ground), every cell one walks on in the quad list of its class.
    sevii-lawn-holes: `eased` ({water cell: its eased corners}, hole_outline.eased_corners): the lid has a triangle over each, in the class of the land beside it (on x, else on z)
    (a quad whose last two points are one: write_faces reads four points), its far sides the cut points the bank and the bed end at."""
    out, yellow = {}, yellow_ground(fm)
    for z in range(len(fm['tiles'])):
        for x in range(len(fm['tiles'][0])):
            cls = cell_class(fm, x, z, yellow)
            if cls in ('water', 'blocked') or (x, z) in holes:
                continue
            out.setdefault(cls, []).append([(x + dx, ground(x + dx, z + dz), z + dz) for dx, dz in ((-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5))])
    for cell, corners in sorted((eased or {}).items()):
        for corner in corners:
            beside = (cell[0] + corner[0], cell[1]) if hole_outline.is_land(fm['tiles'], cell[0] + corner[0], cell[1]) else (cell[0], cell[1] + corner[1])
            cls = cell_class(fm, beside[0], beside[1], yellow)
            tri = [(px, ground(px, pz), pz) for px, pz in hole_outline.cut_points(cell, corner)]
            out.setdefault(cls, []).append(tri + [tri[-1]])
    return out


# SV-3, SV-4: what the donor model draws, measured from its own triangles. A face is floor when its normal points up at least as much
# as the importer calls a floor face (terrain/scenery_kinds FLOOR_NORMAL), and wall when it points up less than its complement.
FLOOR_NORMAL = 0.65


def _area(t):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
    return 0.5 * math.sqrt((uy * vz - uz * vy) ** 2 + (uz * vx - ux * vz) ** 2 + (ux * vy - uy * vx) ** 2)


def _normal_y(t):
    (ax, ay, az), (bx, by, bz), (cx, cy, cz) = t
    ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
    nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
    n = math.sqrt(nx * nx + ny * ny + nz * nz)
    return abs(ny) / n if n else 0.0


CAVE_WALL_MIN, CAVE_WALL_MAX = 2.0, 3.0      # D-1159: a stand-in cave's rock stands between these (tiles): never lower than a person is tall, never a tower


def cliff_run(spans):
    """D-1159: how high the steep faces of one cell stand when stacked: the length of the union of their vertical spans [(lo, hi)] (a ledge's gap between
    two steep faces is not counted)."""
    total, end = 0.0, -math.inf
    for lo, hi in sorted(spans):
        lo = max(lo, end)
        if hi > lo:
            total += hi - lo
            end = hi
    return total


def raised_wall_height(runs):
    """D-1159 ("Yes raise it for 1.0.0"): a stand-in cave's wall height, from the stacked steep run of each cell the donor's cliffs stand on: the 90th percentile
    of those runs (linear between neighbours), clamped to CAVE_WALL_MIN..CAVE_WALL_MAX. The median (0.8 to 1 tile) left the walls one short block, under
    the person who walks beside them."""
    runs = sorted(runs)
    if not runs:
        raise SeviiError('the donor has no cliff run to measure')
    at = 0.9 * (len(runs) - 1)
    lo = math.floor(at)
    p90 = runs[lo] + (runs[min(lo + 1, len(runs) - 1)] - runs[lo]) * (at - lo)
    return min(CAVE_WALL_MAX, max(CAVE_WALL_MIN, p90))


# tanoby-built-stone: the tileset FireRed builds of cut stone, and Let's Go's nearest: Route 23's (area, model, material).
BUILT_TILESETS = ('secondary/tanoby_ruins',)
BUILT_STONE = ('area01', 'road023_00', 'stone01_area01')


def built_stone(fm):
    return secondary(fm) in BUILT_TILESETS


def built_looks(looks):
    """A built room's walls: one straight stone face, no cliff pieces, terraces or second picture."""
    return dict(floor=looks['floor'], wall=BUILT_STONE[2], wall_height=looks['wall_height'])


def donor_looks(mat_tris, cliffs=False, own=None):
    """SV-3, SV-4: from the donor's triangles [(material, triangle)] (tiles): its floor material (the one covering the most
    up-facing area), its wall material (the most steep area) and its wall height (the median, over the cells its steep faces
    stand on, of how high they reach above the lowest of them in that cell; for `cliffs`, D-1159: the 90th percentile of each cell's stacked steep run, from
    2.0 to 3.0 tiles). No height or name is typed.
    `cliffs` (a Sevii cave, D-1136, BUG-9880a27e): the wall is the largest steep material that is a cliff (SV-4: the donor's largest
    rock/cliff material; cliff followed by a digit, as area_rules.is_cliff_face reads it), the height is measured on the faces of cliff
    materials only, and `top` is the largest up-facing cliff material (the wall's own when the donor has none): the donor's columns and
    ground pictures are no rock wall. A donor with no cliff material stops the import (SeviiError). The outdoor caller keeps today's reading."""
    floor, wall, cells, top = {}, {}, {}, {}
    spans = {}      # D-1159: a cliff cell's steep faces' vertical spans
    for mat, t in mat_tris:
        ny, a = _normal_y(t), _area(t)
        is_cliff = bool(re.match(r'cliff\d', mat or ''))
        if ny >= FLOOR_NORMAL:
            floor[mat] = floor.get(mat, 0.0) + a
            if is_cliff:
                top[mat] = top.get(mat, 0.0) + a
        elif ny < 1.0 - FLOOR_NORMAL and (is_cliff or not cliffs):
            wall[mat] = wall.get(mat, 0.0) + a
            c = (math.floor(sum(v[0] for v in t) / 3 + 0.5), math.floor(sum(v[2] for v in t) / 3 + 0.5))
            lo, hi = cells.get(c, (math.inf, -math.inf))
            cells[c] = (min(lo, min(v[1] for v in t)), max(hi, max(v[1] for v in t)))
            spans.setdefault(c, []).append((min(v[1] for v in t), max(v[1] for v in t)))
    if own:      # donors-own-floor: the floor (and top) named for the donor's own pack, where it has one, before a shared sheet of more area
        floor = {m: a for m, a in floor.items() if m and '_' + own in m} or floor
        top = {m: a for m, a in top.items() if '_' + own in m} or top
    if not floor or not wall:
        raise SeviiError(f"the donor has no {'floor' if not floor else 'cliff wall' if cliffs else 'wall'} faces")
    looks = dict(floor=max(floor, key=floor.get), wall=max(wall, key=wall.get),
                 wall_height=statistics.median(hi - lo for lo, hi in cells.values()))
    if cliffs:
        looks['wall_height'] = raised_wall_height([cliff_run(v) for v in spans.values()])      # D-1159
        looks['top'] = max(top, key=top.get) if top else looks['wall']
    return looks


def ceiling_material(mat_tris):
    """Q2 (BUG-2cf6cddb): the donor's own cave ceiling, the largest of its `tenjo*` materials (Let's Go's cave ceiling pieces) by area, or None when it draws none. A Sevii cave
    has no ceiling over the cells one walks on; the lids of its blocked cells wear this picture where the donor has one."""
    area = {}
    for mat, t in mat_tris:
        if (mat or '').startswith('tenjo'):
            area[mat] = area.get(mat, 0.0) + _area(t)
    return max(area, key=area.get) if area else None


def outdoor_looks(mat_tris, own=None):
    """BUG-a30905d0 (as BUG-9880a27e for the caves): a Sevii island map's walls are the donor's cliff, as its caves' are: the wall is the donor's largest steep
    cliff material, its top the largest up-facing cliff material (not the wall's side picture laid flat), the height D-1159's. A donor that draws no cliff
    keeps `donor_looks`' outdoor reading (its largest steep material, the median height): no map stops for it."""
    try:
        looks = donor_looks(mat_tris, cliffs=True, own=own)
    except SeviiError:
        return donor_looks(mat_tris, own=own)
    looks.update(terrace_looks(mat_tris, looks))
    return looks


TERRACE_BAND_MIN, TERRACE_BAND_MAX = 0.6, 1.2      # a terrace band of the donor's hillside stands about a tile: never a sliver, never a tall slab
TERRACE_STEP = 0.10         # tiles each band stands out from the one above it (the donor's bands lean 15 to 45 degrees: a vertical band with a ledge has the same step)
TERRACE_LIP = 0.12          # the rim: a strip of the cliff top's picture this high, standing this much (TERRACE_LIP_OUT) over the top band's face
TERRACE_LIP_OUT = 0.06
SPRING_RIM_OUT, SPRING_RIM_UP = 0.2, 0.2      # tiles: ember-spa-rim (BUG-380da43a): a hot spring's stone rim, this far into the pool, its top this far over the floor
SPRING_STEP_UP = 0.1      # tiles: the rim on a side one walks in from: a low step, not a wall
SPRING_RIM_RGB = (166, 131, 120)      # FireRed's own: the mean of the red-brown stone round Ember Spa's water (its metatiles' pictures)


def terrace_looks(mat_tris, looks):
    """BUG-a30905d0 (the owner's word: the walls read as boxes, not rock): what the donor's own hillside is made of, read from its triangles
    [(material, triangle)] (tiles): its cliff pieces (a town's `cliff_01`, `cliff_02`, `cliff_03`) are terraces of about a tile each, in two or three cliff
    pictures, with a soil band between and a grass rim. Returns `wall2` (the next largest steep cliff material after `looks['wall']`), `band_height` (the median
    stacked steep run of one cell of that material, TERRACE_BAND_MIN..MAX), and `ledge` (the largest up-facing soil material: the band between two terraces;
    the cliff top's when the donor has none). A donor with no second cliff material returns {}: its walls stay one face."""
    steep, up, spans = {}, {}, {}
    for mat, t in mat_tris:
        if _normal_y(t) >= FLOOR_NORMAL and re.match(r'cliff\d+_\w*soil', mat or ''):
            up[mat] = up.get(mat, 0.0) + _area(t)      # the soil band of a cliff piece (cliff03_area02_soil09_area02: a cliff material that names its soil), not the ground's
        if not re.match(r'cliff\d', mat or ''):
            continue
        if _normal_y(t) < 1.0 - FLOOR_NORMAL:
            steep[mat] = steep.get(mat, 0.0) + _area(t)
            c = (math.floor(sum(v[0] for v in t) / 3 + 0.5), math.floor(sum(v[2] for v in t) / 3 + 0.5))
            spans.setdefault(mat, {}).setdefault(c, []).append((min(v[1] for v in t), max(v[1] for v in t)))
    others = {m: a for m, a in steep.items() if m != looks['wall']}
    if not others:
        return {}
    wall2 = max(sorted(others), key=others.get)
    band = statistics.median(cliff_run(v) for v in spans[wall2].values())
    return dict(wall2=wall2, band_height=min(TERRACE_BAND_MAX, max(TERRACE_BAND_MIN, band)),
                ledge=max(sorted(up), key=up.get) if up else looks.get('top', looks['wall']))


def wall_runs(fm, is_wall):
    """SV-4: the faces of FireRed's walls: for each cell `is_wall(x, z)` names, its top, and each side that meets a cell it does
    not (a cell one stands on, water, or the map's edge): [(x, z, side)] with side None for the top, else (dx, dz)."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    out = []
    for z in range(h):
        for x in range(w):
            if not is_wall(x, z):
                continue
            out.append((x, z, None))
            for d in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, nz = x + d[0], z + d[1]
                if 0 <= nx < w and 0 <= nz < h and not is_wall(nx, nz):
                    out.append((x, z, d))
    return out


def glb_faces(path, detail=False, only=None):
    """[(material, [(x, y, z) * 3], [(u, v) * 3])] of every textured triangle of a glb, in its world (the donor as the
    importer converts it): the faces donor_looks and picture_rate read. `detail`: (the material's whole name, triangle, uvs, the node's name) instead,
    for the cliff pieces' own pictures and nodes (cliff_mesh). `only`: the faces of the materials of that name alone; no other primitive is decoded."""
    import json as _json
    import struct
    import world_fit
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = _json.loads(b[20:20 + n])
    start = 20 + n + 8

    def acc(i):
        a = j['accessors'][i]
        v = j['bufferViews'][a['bufferView']]
        comp = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]
        fmt = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]
        size = struct.calcsize(fmt)
        stride = v.get('byteStride', size * comp)
        off = start + v.get('byteOffset', 0) + a.get('byteOffset', 0)
        return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(a['count'])]
    children = {c for nd in j['nodes'] for c in nd.get('children', [])}
    roots = j['scenes'][j.get('scene', 0)]['nodes'] if 'scenes' in j else [i for i in range(len(j['nodes'])) if i not in children]
    stack = [(r, [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]) for r in roots]
    out = []
    while stack:
        i, parent = stack.pop()
        nd = j['nodes'][i]
        m = world_fit.mat_mul(parent, world_fit.node_matrix(nd))
        for prim in (j['meshes'][nd['mesh']]['primitives'] if 'mesh' in nd else []):
            if 'TEXCOORD_0' not in prim['attributes']:
                continue
            if only is not None and (j['materials'][prim['material']].get('name', '') if 'material' in prim else '').split('|')[0] != only:
                continue
            pos = [tuple(m[r][0] * x + m[r][1] * y + m[r][2] * z + m[r][3] for r in range(3)) for x, y, z in acc(prim['attributes']['POSITION'])]
            uv = acc(prim['attributes']['TEXCOORD_0'])
            idx = [k[0] for k in acc(prim['indices'])] if 'indices' in prim else list(range(len(pos)))
            full = j['materials'][prim['material']].get('name', '') if 'material' in prim else ''
            if detail and 'TEXCOORD_1' in prim['attributes'] and 'material' in prim:
                # a cliff the donor draws with its SIDE picture set (side_uv 1): the picture runs by height, not by the ground's own set. The stored pictures are
                # upright and the donor's v is 0 at the foot (the kit's V-from-the-bottom case): (u1, 1 - v1)
                lg = j['materials'][prim['material']].get('extras', {}).get('lg', {})
                if lg.get('side_uv') == 1 and full.partition('|')[2].startswith('cliff'):
                    uv = [(u1, 1.0 - v1) for u1, v1 in acc(prim['attributes']['TEXCOORD_1'])]
            mat = full.split('|')[0]
            for t in range(0, len(idx) - 2, 3):
                k = idx[t:t + 3]
                out.append((full, [pos[q] for q in k], [uv[q] for q in k], nd.get('name', '')) if detail else (mat, [pos[q] for q in k], [uv[q] for q in k]))
        for c in nd.get('children', []):
            stack.append((c, m))
    return out


def picture_rate(faces, material):
    """SV-3, SV-4: how many picture units one tile is on the donor's own faces of `material`: the median, over the edges of those
    faces, of the picture's length over the edge's length. A mesh the import makes in that material is mapped at this rate,
    so its picture repeats as often as on the donor. `faces`: glb_faces."""
    ratios = []
    for mat, t, uv in faces:
        if mat != material:
            continue
        for a, b in ((0, 1), (1, 2), (2, 0)):
            d = math.dist(t[a], t[b])
            if d > 0:
                ratios.append(math.dist(uv[a], uv[b]) / d)
    if not ratios:
        raise SeviiError(f"the donor draws nothing in {material}")
    return statistics.median(ratios)


def material_picture(path, material, dest):
    """The picture (png) a glb's material `material` wears, written to `dest`; the path, or None when it wears none."""
    import json as _json
    import struct
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = _json.loads(b[20:20 + n])
    start = 20 + n + 8
    for mat in j.get('materials', []):
        if mat.get('name', '').split('|')[0] != material:
            continue
        tex = mat.get('pbrMetallicRoughness', {}).get('baseColorTexture')
        if tex is None:
            return None
        view = j['bufferViews'][j['images'][j['textures'][tex['index']]['source']]['bufferView']]
        put_picture(b[start + view.get('byteOffset', 0): start + view.get('byteOffset', 0) + view['byteLength']], dest)
        return dest
    return None


def named_picture(path, name, dest):
    """The picture (png) of the glb material whose WHOLE name is `name` (a donor's `cliff02_area02_grass01_com|grass01_com` is a material of its own), written to `dest`; None when it wears none."""
    import json as _json
    import struct
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = _json.loads(b[20:20 + n])
    start = 20 + n + 8
    for mat in j.get('materials', []):
        if mat.get('name', '') != name:
            continue
        tex = mat.get('pbrMetallicRoughness', {}).get('baseColorTexture')
        if tex is None:
            return None
        view = j['bufferViews'][j['images'][j['textures'][tex['index']]['source']]['bufferView']]
        put_picture(b[start + view.get('byteOffset', 0): start + view.get('byteOffset', 0) + view['byteLength']], dest)
        return dest
    return None


# sevii-cave-slabs: where Let's Go stands its cave ladder against its hole: the offset of the ladder piece's middle from the middle of the warp's cell
# (x east, z south, tiles; the piece is not turned). READ from a made file of Let's Go's own cave with a ladder: Diglett's Cave's entrance rooms
# (digletts_cave_north_entrance_1.glb, material ladder001_r023d01): the footprint is x 5.29 to 6.11, z 3.56 to 4.07 on the warp cell (6, 4), so the
# middle lies (-0.30, -0.185) from the cell's middle (the ladder is 0.83 wide along x, 0.51 deep along z), its foot 0.85 under the floor and its top
# 1.07 over it. The rules in world_fill.rs (LADDER_AT, ladder_stand) are the same numbers for the game's own kit ladder.
LADDER_AT = (-0.30, -0.185)
LADDER_SIZE = (0.83, 0.51)      # the donor ladder's width (x) and depth (z) in tiles (kit.json 'ladder' size)
LADDER_FOOT = 0.45              # how far under the floor the piece's foot stands in its shaft (its top then stands about 1.0 over the floor)
SHAFT_DEPTH = 0.9               # how deep the open cell's walls and bottom reach


def ladder_stand(width=LADDER_SIZE[0], depth=LADDER_SIZE[1]):
    """(dx, dz) of the ladder piece's middle from its cell's middle: Let's Go's offset, kept within the cell's width (the shaft is one cell) and with the
    piece's near (south) face, towards the camera behind RED, not past the cell's middle where RED arrives: against the hole's far edge."""
    hw, hd = width / 2, depth / 2
    return (min(max(LADDER_AT[0], -0.5 + hw), 0.5 - hw), min(LADDER_AT[1], -hd))


STEP_FACE_MIN = 0.01     # tiles: a difference of two walls' tops below this is no step


def made_faces(fm, ground, looks, is_wall, holes=(), beds=(), shafts=(), side_faces=True, floors=True):
    """SV-3, SV-4: the map's own faces, in tiles: {'floor': [quad], 'wall': [quad]}, each quad four (x, y, z) corners in
    order round it. Every cell that is not a wall nor water is a floor quad on `ground(x, z)` (FireRed's ground: its ledges);
    every wall cell stands `looks['wall_height']` above the ground at its middle, its top a quad and each side `wall_runs`
    names a quad from the ground up to its top. A cell of `holes` (MB_FALL_WARP) has no floor: one falls through it. A cell of
    `beds` (SV-11: a cave's water, under its pond) has its floor on the ground, which the importer lowered to the pond's bed. `floors` False: a cave, whose floors,
    shafts and pits the plan lays (cave_plan.py): of the floors only the pond beds' are made here."""
    h, w = len(fm['tiles']), len(fm['tiles'][0])
    floor, wall, tops = [], [], []

    def bare(x, z):      # no floor quad on this cell
        return is_wall(x, z) or (fm['tiles'][z][x] == 'W' and (x, z) not in beds) or (x, z) in holes or (x, z) in shafts or (not floors and (x, z) not in beds)

    # BUG-fe5e733b: a ledge is a step on a made floor too: the floor is flat at each side's own height up to the ledge's line, and a face stands on it
    # (spread over two cells the drop left the game's lip in the air, a green bar across the lawn).
    steps = {}      # (cell, the side of it the line lies on)
    for z, row in enumerate(fm['tiles'] if floors else ()):
        for x, c in enumerate(row):
            d = {0x38: (1, 0), 0x39: (-1, 0), 0x3a: (0, -1), 0x3b: (0, 1)}.get((fm.get('behaviors') or [0] * (w * h))[z * w + x]) if c == 'L' else None      # world_fill.rs ledge_drop
            nx, nz = (x + d[0], z + d[1]) if d else (-1, -1)
            if not (0 <= nx < w and 0 <= nz < h) or bare(x, z) or bare(nx, nz):
                continue
            high, low = ground(x, z), ground(nx, nz)
            if high - low <= STEP_FACE_MIN:
                continue
            steps[((x, z), d)] = steps[((nx, nz), (-d[0], -d[1]))] = True
            a = (x + d[0] * .5 - d[1] * .5, z + d[1] * .5 + d[0] * .5)
            b = (x + d[0] * .5 + d[1] * .5, z + d[1] * .5 - d[0] * .5)
            wall.append([(a[0], low, a[1]), (b[0], low, b[1]), (b[0], high, b[1]), (a[0], high, a[1])])

    def corner(x, z, dx, dz):
        on_line = ((x, z), (int(dx * 2), 0)) in steps or ((x, z), (0, int(dz * 2))) in steps
        return ground(x, z) if on_line else ground(x + dx, z + dz)

    for z in range(h):
        for x in range(w):
            if bare(x, z):
                continue
            floor.append([(x + dx, corner(x, z, dx, dz), z + dz) for dx, dz in ((-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5))])
    for x, z, side in wall_runs(fm, is_wall):
        top = ground(x, z) + looks['wall_height']
        if side is None:
            (tops if 'top' in looks else wall).append([(x + dx, top, z + dz) for dx, dz in ((-.5, -.5), (-.5, .5), (.5, .5), (.5, -.5))])     # facing up
            continue
        if not side_faces:
            continue
        sx, sz = side
        # the side's two corners, seen from the cell it meets (counter-clockwise from outside)
        a = (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5)
        b = (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)
        wall.append([(a[0], ground(*a), a[1]), (b[0], ground(*b), b[1]), (b[0], top, b[1]), (a[0], top, a[1])])
    # sevii-cave-slabs: a ladder's cell (`shafts`) is an open shaft, as Let's Go's own caves have: no floor on it (above), its four sides from the floor down to
    # SHAFT_DEPTH, facing in (each is the side of the neighbouring cell that looks at the shaft), and a bottom.
    # made-cave-walls-133: a fall warp's cell (`holes`) is a pit too: without sides and a bottom one looked under the floor at what lies there. Its bottom is no
    # floor (a wall's picture, dark at that depth); between two pit cells no side stands.
    pits = set(shafts) | set(holes) if floors else set()
    for x, z in sorted(pits):
        g = ground(x, z)
        (floor if (x, z) in shafts else wall).append([(x + dx, g - SHAFT_DEPTH, z + dz) for dx, dz in ((-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5))])
        for sx, sz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, nz = x - sx, z - sz     # the neighbour whose side faces the shaft
            if (nx, nz) in pits:
                continue
            a = (nx + sx * .5 - sz * .5, nz + sz * .5 + sx * .5)
            b = (nx + sx * .5 + sz * .5, nz + sz * .5 - sx * .5)
            wall.append([(a[0], g - SHAFT_DEPTH, a[1]), (b[0], g - SHAFT_DEPTH, b[1]), (b[0], g, b[1]), (a[0], g, a[1])])
    # icefall-dunsparce: a face between two walls of different top (a terrace step: the ground under them rises): on the higher cell's side towards the
    # lower one, from the lower top to the higher (a side was made only against a cell that is no wall, so the step stood open and black under its top).
    for z in range(h):
        for x in range(w):
            if not is_wall(x, z) or (x, z) in holes:
                continue
            top = ground(x, z) + looks['wall_height']
            for sx, sz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, nz = x + sx, z + sz
                if not (0 <= nx < w and 0 <= nz < h and is_wall(nx, nz)) or (nx, nz) in holes:
                    continue
                low = ground(nx, nz) + looks['wall_height']
                if top - low <= STEP_FACE_MIN:
                    continue
                a = (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5)
                b = (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)
                wall.append([(a[0], low, a[1]), (b[0], low, b[1]), (b[0], top, b[1]), (a[0], top, a[1])])
    return dict(floor=floor, wall=wall, **(dict(top=tops) if 'top' in looks else {}))


def terraced_faces(fm, ground, looks, is_wall, holes=(), beds=(), shafts=(), floors=True):
    """BUG-a30905d0: `made_faces`, but each side of a wall is the donor's hillside in terraces and not one tall quad: `n` bands (about
    `looks['band_height']` each, never fewer than two) in the donor's two cliff pictures by turns (`wall`, `wall2`), each standing out of the one above it
    by TERRACE_STEP (the same on every side: two faces that meet at a corner meet edge to edge, no slot between them), a ledge of the soil band (`ledge`, facing up) between two bands, and the cliff top's
    rim (`lip`: TERRACE_LIP high, TERRACE_LIP_OUT over the top band, with a strip of the cliff top on top of the rim's edge). No face stands more than a
    band high. The floors and the lids are `made_faces`'. A donor with no `band_height` is `made_faces`' one face."""
    # made-cave-walls-133: the terraces stand in the place of the walls' sides only: the faces of a shaft, a pit and of a step between two walls stay (all were
    # thrown away with the sides, which left a ladder's shaft, and under a higher wall's top, open).
    made = made_faces(fm, ground, dict(looks, top=looks.get('top')) if 'band_height' in looks else looks, is_wall, holes, beds, shafts, side_faces='band_height' not in looks, floors=floors)
    if 'band_height' not in looks:
        return made
    made.setdefault('top', [])
    made.update(wall2=[], ledge=[], lip=[], rim=[])
    n = max(2, round(looks['wall_height'] / looks['band_height']))
    def ends(x, z, side):
        sx, sz = side
        return (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5), (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)

    sides = [(x, z, side) for x, z, side in wall_runs(fm, is_wall) if side is not None]
    # icefall-fall-panels: the ways the faces at each corner of the grid stand out; a corner is pushed out along all of them (a mitre), so a face and its
    # neighbour end on the same edge at an outer and at an inner corner.
    turned = {}
    for x, z, side in sides:
        for p in ends(x, z, side):
            turned.setdefault(p, set()).add(side)
    out = [(n - 1 - k) * TERRACE_STEP for k in range(n)]                      # how far band k stands out of the top band's face
    # ember-spa-rim: the faces over a hot spring; their rim is pushed out on the wall's own corners (`at`), so two pieces meet at a corner as the faces do
    behaviours, width = fm.get('behaviors') or [], len(fm['tiles'][0])
    spring = lambda x, z: bool(behaviours) and 0 <= x < width and 0 <= z < len(fm['tiles']) and behaviours[z * width + x] == MB_HOT_SPRINGS
    rimmed = [(x, z, side) for x, z, side in sides if spring(x + side[0], z + side[1])]
    met = collections.Counter(p for x, z, side in rimmed for p in ends(x, z, side))      # a point one rim face alone has is where the rim ends
    for x, z, side in sides:
        a, b = ends(x, z, side)
        top = ground(x, z) + looks['wall_height']
        ya, yb = ground(*a), ground(*b)
        ysa = [ya + (top - ya) * k / n for k in range(n + 1)]
        ysb = [yb + (top - yb) * k / n for k in range(n + 1)]
        at = lambda p, o, y: (p[0] + sum(s[0] for s in turned[p]) * o, y, p[1] + sum(s[1] for s in turned[p]) * o)
        for k in range(n):
            kind = 'wall2' if k % 2 else 'wall'
            made[kind].append([at(a, out[k], ysa[k]), at(b, out[k], ysb[k]), at(b, out[k], ysb[k + 1]), at(a, out[k], ysa[k + 1])])
            if k + 1 < n:
                made['ledge'].append([at(a, out[k + 1], ysa[k + 1]), at(a, out[k], ysa[k + 1]), at(b, out[k], ysb[k + 1]), at(b, out[k + 1], ysb[k + 1])])
        o = TERRACE_LIP_OUT
        made['lip'].append([at(a, o, top - TERRACE_LIP), at(b, o, top - TERRACE_LIP), at(b, o, top), at(a, o, top)])
        made['top'].append([at(a, 0, top), at(a, o, top), at(b, o, top), at(b, 0, top)])
        if (x, z, side) in rimmed:
            o, up, foot = out[0] + SPRING_RIM_OUT, ground(x, z) + SPRING_RIM_UP, ground(x + side[0], z + side[1])
            made['rim'].append([at(a, o, foot), at(b, o, foot), at(b, o, up), at(a, o, up)])
            back = [at(a, 0, foot), at(b, 0, foot), at(b, 0, up), at(a, 0, up)]      # the cell's edge, both ways round: the water's sheet and its bed end inside the rim
            made['rim'] += [back, back[::-1]]
            made['rim'].append([at(a, 0, up), at(a, o, up), at(b, o, up), at(b, 0, up)])
            for p in (a, b):
                if met[p] == 1:
                    end = [at(p, 0, foot), at(p, o, foot), at(p, o, up), at(p, 0, up)]
                    made['rim'] += [end, end[::-1]]
    height = len(fm['tiles'])
    for z in range(height):
        for x in range(width):
            if not spring(x, z):
                continue
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):      # the sides one walks in from: FireRed's steps
                nx, nz = x + dx, z + dz
                if spring(nx, nz) or not (0 <= nx < width and 0 <= nz < height) or is_wall(nx, nz):
                    continue
                a, b = ends_of_step = ((x + dx * .5 - dz * .5, z + dz * .5 + dx * .5), (x + dx * .5 + dz * .5, z + dz * .5 - dx * .5))
                up, foot = ground(nx, nz) + SPRING_STEP_UP, ground(x, z)
                edge = lambda p, y: (p[0], y, p[1])
                into = lambda p, y: (p[0] - dx * SPRING_RIM_OUT, y, p[1] - dz * SPRING_RIM_OUT)
                back = [edge(a, foot), edge(b, foot), edge(b, up), edge(a, up)]
                face = [into(a, foot), into(b, foot), into(b, up), into(a, up)]
                made['rim'] += [back, back[::-1], face, face[::-1], [edge(a, up), into(a, up), into(b, up), edge(b, up)]]
                for p in ends_of_step:
                    end = [edge(p, foot), into(p, foot), into(p, up), edge(p, up)]
                    made['rim'] += [end, end[::-1]]
    return made


# BUG-eb1fffef: a Kanto cave's own cliff picture. Let's Go names the cliff pictures of its caves cliffNNN_..._<area>
# (cliff002_01_r020d01_grd003 in Mt. Moon and the Seafoam Islands, cliff001_03_r011d01_grd004_03 in Diglett's Cave); its gate
# models (cavegate01_*_com), floors (grd*) and crystals are no cliff, whatever they cover steeply.
CAVE_CLIFF = re.compile(r'^cliff\d+_')


def cave_cliff_looks(mat_tris):
    """BUG-eb1fffef: a cave's own rock, from its scenes' faces [(material, triangle)] (tiles): of the materials in a cave cliff's
    picture (CAVE_CLIFF), the one on the most steep area, and how high its steep faces stand over their cells (the median of
    each cell's reach, as donor_looks measures a donor's walls). Returns dict(wall=material, wall_height=tiles); a cave that
    draws no cliff stops the import by name (SeviiError)."""
    area, cells = {}, {}
    for mat, t in mat_tris:
        if CAVE_CLIFF.match(mat) and _normal_y(t) < 1.0 - FLOOR_NORMAL:
            area[mat] = area.get(mat, 0.0) + _area(t)
    if not area:
        raise SeviiError('the cave draws no cliff (no steep face in a cliffNNN_ picture)')
    wall = max(sorted(area), key=area.get)
    for mat, t in mat_tris:
        if mat == wall and _normal_y(t) < 1.0 - FLOOR_NORMAL:
            c = (math.floor(sum(v[0] for v in t) / 3 + 0.5), math.floor(sum(v[2] for v in t) / 3 + 0.5))
            lo, hi = cells.get(c, (math.inf, -math.inf))
            cells[c] = (min(lo, min(v[1] for v in t)), max(hi, max(v[1] for v in t)))
    return dict(wall=wall, wall_height=statistics.median(hi - lo for lo, hi in cells.values()))


def rock_least(ground, x, z):
    """BUG-eb1fffef: how high cell (x, z)'s rock top must stand to count as drawn: the highest ground over the cell plus twice the
    importer's cover threshold (world_fit.HIGH). The cover count takes each triangle's ground at its centroid
    (wall_faces.drawn_samples), so the cell is sampled finely (an eighth of a tile) and at the centroids of either way of cutting its
    top into two triangles: a spike of ground between coarser samples left a triangle of the top under the threshold."""
    import world_fit
    pts = [(i / 8 - .5, j / 8 - .5) for i in range(9) for j in range(9)] + [(a / 6, b / 6) for a in (-1, 1) for b in (-1, 1)]
    return max(ground(x + dx, z + dz) for dx, dz in pts) + 2 * world_fit.HIGH


LID_STEP = 0.02      # cave-rock-lids: a step between two neighbouring boxes' tops over this is closed by a face


def rock_faces(cells, open_sides, ground, height, least):
    """BUG-eb1fffef: the cave's own rock on the blocked cells its scenes leave bare, as the Sevii caves' rock walls are made
    (SV-4: a top and the sides one meets, in the cave's cliff picture). `cells`: the cells; `open_sides`: {cell: [(dx, dz)]}, the
    sides of each that meet a cell one walks on and show nothing. Each side stands on the ground of the cell it faces
    (`ground(x, z)`, sampled a quarter of a tile into that cell, so a cell whose own ground is the rock's top never lifts it) up to
    the cell's top; the top covers the whole cell, `height` over the highest ground its sides stand on (its own ground when it has
    no such side), and never under `least(x, z)` (how high the cell must be drawn to show: its own ground's highest sample plus the
    importer's cover threshold, so what is made counts as drawn). Where two neighbouring boxes' tops differ, the higher one has a face down to the lower top on that side (cave-rock-lids). Returns {'wall': [quad]} as made_faces does."""
    quads = []
    plan = {}
    for x, z in sorted(cells):
        sides = sorted(open_sides.get((x, z), ()))
        feet = {}
        for sx, sz in sides:
            # the side's two corners, seen from the cell it meets (counter-clockwise from outside), as made_faces lays them
            a = (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5)
            b = (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)
            feet[(sx, sz)] = [(p, ground(p[0] + sx * .25, p[1] + sz * .25)) for p in (a, b)]
        base = max((y for f in feet.values() for _, y in f), default=ground(x, z))
        plan[(x, z)] = (feet, max(base + height, least(x, z)))
    for x, z in sorted(cells):
        feet, top = plan[(x, z)]
        # VR-BOXES: a top only where a neighbouring box shares it; a lone box is its bare sides, never a flat plate on the floor
        shares = any((x + dx, z + dz) in cells for dx, dz in ((0, -1), (0, 1), (-1, 0), (1, 0)))
        if shares:
            quads.append([(x + dx, top, z + dz) for dx, dz in ((-.5, -.5), (-.5, .5), (.5, .5), (.5, -.5))])     # facing up
        for (sx, sz), ((a, ya), (b, yb)) in sorted(feet.items()):
            quads.append([(a[0], ya, a[1]), (b[0], yb, b[1]), (b[0], top, b[1]), (a[0], top, a[1])])
        # cave-rock-lids: where a neighbouring box's top is lower, this box's side toward it stands from that top up to this one, so no gap is left between two lids
        for sx, sz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (x + sx, z + sz)
            if n in plan and top - plan[n][1] > LID_STEP and (sx, sz) not in feet:
                low = plan[n][1]
                a = (x + sx * .5 - sz * .5, z + sz * .5 + sx * .5)
                b = (x + sx * .5 + sz * .5, z + sz * .5 - sx * .5)
                quads.append([(a[0], low, a[1]), (b[0], low, b[1]), (b[0], top, b[1]), (a[0], top, a[1])])
    return dict(wall=quads)


WHITE_STEPS = frozenset((0x89, 0x91))      # FireRed's grey steps with white edges (Bond Bridge, Water Path, Navel Rock, the Sevii ledges)
STEP_NOSE = 0.12                             # tiles: how wide a tread's white edge is
STEP_GREY, STEP_WHITE = (123, 123, 131), (232, 238, 248)      # read from metatile 0x91 of general
STEP_EDGE = 0.05      # tiles: how high a stone tread's front edge stands over the walked ground


def rock_steps(fm, ground, noses=None):
    """sevii-rock-steps (BUG-9f535b9a): (treads, fronts) for FireRed's rock stairs (MB_ROCK_STAIRS), two treads a cell across the way up, each flat at the
    ground of its middle and STEP_EDGE over it, with its front edge down to the ground there. The way down is the cell's lowest side; on level ground, south."""
    w = len(fm['tiles'][0])
    behaviours = fm.get('behaviors') or []
    treads, fronts = [], []
    for i, b in enumerate(behaviours):
        if b != MB_ROCK_STAIRS:
            continue
        x, z = i % w, i // w
        low = min(((0, 1), (0, -1), (1, 0), (-1, 0)), key=lambda d: ground(x + d[0] / 2, z + d[1] / 2))
        if ground(x, z) - ground(x + low[0] / 2, z + low[1] / 2) <= 0.02:
            low = (0, 1)
        dx, dz = low
        at = lambda s, t: (x + dx * s + abs(dz) * t, z + dz * s + abs(dx) * t)      # s: down the stairs, t: across them
        for s0, s1 in ((-0.5, 0.0), (0.0, 0.5)):
            top = ground(*at((s0 + s1) / 2, 0)) + STEP_EDGE
            corners = [at(s, t) for s in (s0, s1) for t in (-0.5, 0.5)]
            x0, x1 = min(c[0] for c in corners), max(c[0] for c in corners)
            z0, z1 = min(c[1] for c in corners), max(c[1] for c in corners)
            treads.append([(x0, top, z0), (x1, top, z0), (x1, top, z1), (x0, top, z1)])
            if noses is not None:      # the white edge along the tread's lower side
                edge = [at(sn, t) for sn in (s1 - STEP_NOSE, s1) for t in (-0.5, 0.5)]
                x0, x1 = min(c[0] for c in edge), max(c[0] for c in edge)
                z0, z1 = min(c[1] for c in edge), max(c[1] for c in edge)
                y = top + 0.004
                noses.append([(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)])
            # the edge's two ends, so ordered that its face looks down the stairs
            a, c = at(s1, -0.5 * (dz - dx)), at(s1, 0.5 * (dz - dx))
            ya, yc = min(ground(*a), top), min(ground(*c), top)
            if top - min(ya, yc) > 0.005:
                fronts.append([(a[0], top, a[1]), (a[0], ya, a[1]), (c[0], yc, c[1]), (c[0], top, c[1])])
    return treads, fronts


def picture_size(path):
    """(width, height) of a picture file: a PNG, or the KTX2 a glb holds (material_picture writes a donor's picture out as it lies there)."""
    import struct

    import mips
    with open(path, 'rb') as f:
        head = f.read(28)
    if mips.is_ktx2(head):
        return struct.unpack_from('<II', head, 20)
    from PIL import Image
    with Image.open(path) as im:
        return im.size


def is_strip(path):
    """Rule P's strip: a picture three or more times wider than high (a cliff's side picture)."""
    wide, high = picture_size(path)
    return wide >= 3 * high


def up_picture(measured, faces, looks, kind, dest):
    """top-strip: the picture for a face that looks up (`kind`: 'top' or 'ledge') of a made cliff, written to `dest`, and the material it is of. `looks[kind]`'s
    where that is no strip; else the donor's soil band, else its floor, the first that is no strip (Road007's cliff top is 512 by 128, and route7 stopped on it);
    where every one is a strip, a square cut out of the middle of the first."""
    first = None
    for material in (looks[kind], looks.get('ledge'), looks.get('floor')):
        path = material and material_picture(measured, material, dest)
        if not path:
            continue
        if not os.path.exists(path) or not is_strip(path):      # (rule P reads the files that are there)
            return path, material
        first = first or material
    if first is None:
        return None, looks[kind]
    path = material_picture(measured, first, dest)
    wide, high = picture_size(path)
    left = (wide - high) // 2
    save_picture(picture_rgba(path).crop((left, 0, left + high, high)), dest)
    return dest, first


def write_steps(out, fm, ground, colour=None):
    """BUG-9f535b9a on Let's Go's own maps: the treads of `rock_steps` as stone blocks down to the ground, one glb at `out`; how many (none: no file)."""
    treads, _ = rock_steps(fm, ground)
    if treads:
        import import_letsgo_rooms as rooms
        boxes = []
        for t in treads:
            (x0, top, z0), (x1, _, z1) = t[0], t[2]
            low = min(ground(x, z) for x in (x0, x1) for z in (z0, z1))
            boxes.append(((x0, min(low, top) - 0.02, z0), (x1, top, z1)))
        rooms._made_parts(out, [('stone_step', colour or (0.66, 0.62, 0.55, 1.0), boxes)])
    return len(treads)


def foot_of(ground):
    """Rule C (BUG-74a32a17): the ground a made-rock vertex stands over, the highest floor that touches its place: the game lowers the rock toward it and never
    under it, so a side whose top edge carries a walked floor stays."""
    return lambda x, z: max(ground(x + dx, z + dz) for dx in (-0.05, 0.05) for dz in (-0.05, 0.05))


def write_faces(path, faces, pictures, rates, meshes=None, mesh_pictures=None, foot=None):
    """The faces as one glb: a mesh per kind ('floor', 'wall') in its picture (`pictures[kind]`, a png) mapped at the donor's
    own rate (`rates[kind]`, picture units to a tile): a floor by its x and z, a wall by its length along and its height. `foot` (foot_of): every mesh that is
    no floor carries in a second UV set the ground under each vertex, the mark of made rock the camera lowers."""
    from gf2glb import GLB
    g = GLB()
    g.j['nodes'].append(dict(name='sevii', children=[]))
    for kind, quads in sorted(faces.items()):
        if not quads:
            continue
        base = kind.split('@')[0]      # `top@rock`: a top in another picture
        if (kind.startswith('floor') or base in ('top', 'ledge')) and pictures[kind] and os.path.exists(pictures[kind]):      # rule P: a strip cannot reach a face that looks up, whatever chose it
            wide, high = picture_size(pictures[kind])
            if wide >= 3 * high:
                raise SeviiError(f'{os.path.basename(path)}: the kind {kind} looks up and its picture {os.path.basename(pictures[kind])} is a strip ({wide} by {high})')
        pos, nrm, uv, idx = [], [], [], []
        r = rates[kind]
        for q in quads:
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = q[0], q[1], q[2]
            ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
            nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
            ln = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
            if base in ('wall', 'wall2', 'top', 'ledge', 'rim') and ny / ln >= FLOOR_NORMAL:
                n = (nx / ln, ny / ln, nz / ln)
                tex = [(p[0] * r, p[2] * r) for p in q]           # a wall's top is mapped as ground is, by x and z
            elif kind.startswith('floor'):
                ny_up = -1.0 if ny / ln < 0 else 1.0          # a floor faces up
                n = (nx / ln * ny_up, ny / ln * ny_up, nz / ln * ny_up)
                tex = [(p[0] * r, p[2] * r) for p in q]
            else:
                n = (nx / ln, ny / ln, nz / ln)
                tex = [((p[0] + p[2]) * r, -p[1] * r) for p in q]      # a side runs along x or z: x + z is the length along it
            k = len(pos)
            pos += q
            nrm += [n] * 4
            uv += tex
            idx += [k, k + 2, k + 1, k, k + 3, k + 2] if kind.startswith('floor') else [k, k + 1, k + 2, k, k + 2, k + 3]
        mid = g.material('sevii_' + kind, pictures[kind], False, False)      # (by kind: a material is kept once a key, so each picture has its own)
        g.j['materials'][mid]['name'] = 'sevii_' + base      # the name the game knows
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2')),
                    indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mid)
        if foot and not kind.startswith('floor'):
            prim['attributes']['TEXCOORD_1'] = g.acc([(foot(p[0], p[2]), 0.0) for p in pos], 'VEC2')
        g.j['meshes'].append(dict(name=kind, primitives=[prim]))
        g.j['nodes'].append(dict(name=kind, mesh=len(g.j['meshes']) - 1))
        g.j['nodes'][0]['children'].append(len(g.j['nodes']) - 1)
    # the donor's own cliff pieces (cliff_mesh): triangles with their own coordinates, a mesh for each of the donor's pictures
    for n_, (mat, tris) in enumerate(sorted((meshes or {}).items())):
        pos, nrm, uv, idx = [], [], [], []
        for verts, uvs in tris:
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = verts
            ux, uy, uz, vx, vy, vz = bx - ax, by - ay, bz - az, cx - ax, cy - ay, cz - az
            nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
            ln = math.sqrt(nx * nx + ny * ny + nz * nz)
            if ln < 1e-12:
                continue
            k = len(pos)
            pos += list(verts)
            nrm += [(nx / ln, ny / ln, nz / ln)] * 3
            uv += [tuple(c) for c in uvs]
            idx += [k, k + 1, k + 2]
        if not pos:
            continue
        mid = g.material('sevii_cliff_%d' % n_, mesh_pictures[mat], False, False)
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True), NORMAL=g.acc(nrm, 'VEC3'), TEXCOORD_0=g.acc(uv, 'VEC2')),
                    indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mid)
        if foot:
            prim['attributes']['TEXCOORD_1'] = g.acc([(foot(p[0], p[2]), 0.0) for p in pos], 'VEC2')
        g.j['meshes'].append(dict(name='cliff_%d' % n_, primitives=[prim]))
        g.j['nodes'].append(dict(name='cliff_%d' % n_, mesh=len(g.j['meshes']) - 1))
        g.j['nodes'][0]['children'].append(len(g.j['nodes']) - 1)
    g.j['scenes'][0]['nodes'] = [0]
    for k in ('textures', 'images'):
        if not g.j[k]:
            del g.j[k]
    g.save(path)
    return path


def step_faces(fm, ground, rock, rate, work):
    """(faces, pictures, rates) of a made island's stairs for write_faces: FireRed's white-edged step tiles (WHITE_STEPS) as grey treads with a white edge, its
    other rock stairs in the island's rock picture `rock` (its rate `rate`); empty where the map has no stairs. kindle-road-steps (BUG-26a22704)."""
    from PIL import Image
    cells = fm.get('cells') or []
    faces, pictures, rates = {}, {}, {}
    for white in (True, False):
        mine = dict(fm, behaviors=[b if (white == (i < len(cells) and cells[i] & 0x3ff in WHITE_STEPS)) else 0 for i, b in enumerate(fm.get('behaviors') or [])])
        noses = [] if white else None
        treads, fronts = rock_steps(mine, ground, noses)
        if not treads:
            continue
        if not white:
            faces.update(floor_step=treads, stepfront=fronts)
            for kind in ('floor_step', 'stepfront'):
                pictures[kind], rates[kind] = rock, rate
            continue
        faces.update(floor_greystep=treads, greyfront=fronts, floor_nose=noses)
        for kind, rgb in (('floor_greystep', STEP_GREY), ('greyfront', STEP_GREY), ('floor_nose', STEP_WHITE)):
            png = os.path.join(work, 'step_%s.png' % kind)
            save_picture(Image.new('RGB', (16, 16), rgb), png)
            pictures[kind], rates[kind] = png, 1.0
    return faces, pictures, rates


# FireRed's mountain rock in the general tileset (the tan mounds and their faces): no grass grows on it (BUG-9f535b9a: before the Trainer Tower)
MOUNTAIN_ROCK = frozenset((*range(0x68, 0x6E), *range(0x70, 0x74), 0x75, *range(0x78, 0x7E), 0x80, 0x82, 0x88, 0x8A, 0x90, 0x92, 0x98, 0x99, 0x9A, 0xA0, 0xA2,
                           0xA8, 0xAA, 0xB2, 0xB3, 0xBA, 0xBB, 0x10F, 0x117, 0x11F))


def rock_wall_cell(fm, x, z):
    """Whether FireRed draws the blocked cell (x, z) as bare rock: mountain rock of the general tileset, or a secondary tileset's BARE_ROCK."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    if not (0 <= x < w and 0 <= z < h) or fm['tiles'][z][x] != 'X' or not fm.get('cells'):
        return False
    mt, sets = fm['cells'][z * w + x] & 0x3ff, fm.get('tilesets') or []
    if mt < 640:
        return 'primary/general' in sets and mt in MOUNTAIN_ROCK
    return any(mt in BARE_ROCK.get(t, frozenset()) for t in sets)


def bare_rock_tops(fm):
    """Whether most of the map's rock walls are FireRed's bare rock (BARE_ROCK)."""
    ids = set().union(*(BARE_ROCK.get(t, frozenset()) for t in fm.get('tilesets') or []))
    w = len(fm['tiles'][0])
    walls = [c & 0x3ff for i, c in enumerate(fm.get('cells') or []) if fm['tiles'][i // w][i % w] == 'X' and c & 0x3ff >= 640]
    return 2 * sum(c in ids for c in walls) > len(walls)


def rock_tops(fm, faces, pictures, rates):
    """navel-rock-exterior-133: on a map of bare rock the tops and the lips of its walls wear the donor's rock ground, not its grass. On any other map the
    lid or lip of a cell FireRed draws as bare rock does (BUG-9f535b9a): those faces go to a kind of their own, `top@rock`, which keeps the material's
    name (write_faces), so the game treats it as the made rock it is."""
    if 'floor_rock' not in pictures:
        return
    whole = bare_rock_tops(fm)
    for kind in ('top', 'lip', 'ledge'):
        if not faces.get(kind):
            continue
        if whole:
            pictures[kind], rates[kind] = pictures['floor_rock'], rates['floor_rock']
            continue
        rock, rest = [], []
        for q in faces[kind]:
            x, z = (int(math.floor(sum(p[i] for p in q) / len(q) + 0.5)) for i in (0, 2))
            (rock if rock_wall_cell(fm, x, z) else rest).append(q)
        if rock:
            faces[kind], faces[kind + '@rock'] = rest, rock
            pictures[kind + '@rock'], rates[kind + '@rock'] = pictures['floor_rock'], rates['floor_rock']


# cave-own-colours (BUG-227b642e, BUG-c9bb7c76): how far (Euclidean, 0..255 a channel) a made cave's floor or wall may lie from the mean colour of its own
# FireRed tileset before it takes another of Let's Go's cave pictures, or its picture is tinted.
COLOUR_FAR = 48
# the Let's Go caves whose floor and wall pictures a made cave may take instead of its donor's
CAVE_DONORS = (('r010d01', 'r010d0101_00'), ('t004d01', 't004d0101_00'), ('r023d01', 'r023d0101_00'), ('r020d01', 'r020d0101_00'), ('r011d01', 'r011d0101_00'))


def colour_far(a, b):
    return math.dist(a, b)


def pick_colour(own, others, target):
    """(index into `others` or None for the cave's own, whether to tint): the own picture within COLOUR_FAR of FireRed's colour `target` stays; else
    the nearest of `others`, tinted to `target` when even that one is far."""
    if colour_far(own, target) <= COLOUR_FAR:
        return None, False
    best = min(range(len(others)), key=lambda i: colour_far(others[i], target), default=None)
    if best is not None and colour_far(others[best], target) <= colour_far(own, target):
        return best, colour_far(others[best], target) > COLOUR_FAR
    return None, True


def picture_rgba(path):
    """A material picture (png, or the KTX2 the importers write) as a PIL RGBA image."""
    from PIL import Image
    import mips
    data = open(path, 'rb').read()
    if mips.is_ktx2(data):
        return Image.fromarray(mips.levels_of(data)[0], 'RGBA')
    with Image.open(path) as im:
        return im.convert('RGBA')


def mean_colour(path):
    """The mean (r, g, b), 0..255, of the picture's texels that are not clear."""
    import numpy as np
    px = np.asarray(picture_rgba(path), dtype=np.float64)
    seen = px[..., 3] > 127
    return tuple((px[..., :3][seen] if seen.any() else px[..., :3].reshape(-1, 3)).mean(axis=0))


def tinted(path, target, dest):
    """The picture at `path` moved so that its mean is `target`, its light and shade kept (each channel scaled toward black, or toward white where
    FireRed's is lighter), written to `dest` as a png."""
    import numpy as np
    from PIL import Image
    px = np.asarray(picture_rgba(path), dtype=np.float64).copy()
    mean = mean_colour(path)
    for i in range(3):
        if target[i] <= mean[i]:
            px[..., i] *= target[i] / max(mean[i], 1e-9)
        else:
            px[..., i] = 255 - (255 - px[..., i]) * (255 - target[i]) / max(255 - mean[i], 1e-9)
    save_picture(Image.fromarray(np.clip(np.rint(px), 0, 255).astype(np.uint8), 'RGBA'), dest)
    return dest
