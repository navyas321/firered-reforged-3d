"""SV-1 to SV-7 (design/SEVII-look-by-rule.md): the Sevii Islands' outdoor and cave maps, which Let's Go has no model of, made
from a Let's Go donor model chosen by FireRed's own data. This module decides, from a map of world.json alone: whether the
Sevii rules make it (SV-1), its donor (SV-2), whether it has sky (SV-7) and how each of its warp cells is drawn (SV-6).
Pure Python: no game file is read here.
"""

# SV-1: FireRed's own list of the Sevii map sections (pret/pokefirered src/region_map.c, sSeviiMapsecs: the three Sevii region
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

# SV-7: the secondary tilesets drawn under the open sky (the map type does not decide: Mt. Ember's summit is UNDERGROUND on one).
SKY_TILESETS = ('secondary/sevii_islands_123', 'secondary/sevii_islands_45', 'secondary/sevii_islands_67',
                'secondary/berry_forest', 'secondary/viridian_forest')

# include/constants/metatile_behaviors.h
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
    """SV-2: the (area, model) the map takes its look from: the first DONORS row naming its secondary tileset and map type.
    A map no row matches stops the import (SeviiError, naming the map and its tileset); the map's name never decides."""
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
    out = {}
    for wp in fm.get('warps', []):
        x, z = wp['at']
        b = behaviours[z * w + x] if z * w + x < len(behaviours) else 0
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
