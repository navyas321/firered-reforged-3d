"""Whether a place of FireRed's stands under the open sky: one rule from one table (open_sky.json), the game's `Map::open_sky` and this
maker's alike. FireRed says it by its border block, what it draws past the map's edge: four sky tiles."""
import json
import os

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'open_sky.json'), encoding='utf-8') as f:
    _TABLE = json.load(f)
TILESETS = frozenset(_TABLE['tilesets'])
TILES = frozenset((tileset, tile) for tileset, tile in _TABLE['tiles'])
METATILE, SECONDARY = 0x3FF, 640      # of a cell's word; the first metatile of a map's second tileset
SEA = 0x15      # MB_OCEAN_WATER


def _tile(place, word):
    mid, tilesets = word & METATILE, place.get('tilesets') or ()
    second = mid >= SECONDARY
    return len(tilesets) > second and (tilesets[second], mid) in TILES


def border(place):
    """FireRed draws the sky past the place's edge."""
    block = place.get('border') or ()
    return len(block) == 4 and all(_tile(place, word) for word in block)


def on_the_sea(place):
    """A dock or a ship's deck: a room to FireRed's map type that holds the sea (a gym's pool is not the sea)."""
    tilesets = place.get('tilesets') or ()
    return bool(place.get('indoor')) and SEA in (place.get('behaviors') or ()) and not (len(tilesets) > 1 and tilesets[1].endswith('_gym'))


def of(place):
    """The place is under the open sky: out of doors by its type, on the sea, under the ground on a tileset drawn out of doors, or with
    the sky for its border."""
    tilesets = place.get('tilesets') or ()
    under_ground = place.get('map_type') == 'MAP_TYPE_UNDERGROUND' and not (len(tilesets) > 1 and tilesets[1] in TILESETS)
    closed = (place.get('indoor') and not on_the_sea(place)) or under_ground
    return border(place) or not closed


def cells(place, width):
    """{(x, z)} of a place with the sky for its border that wear a sky tile: nothing is there."""
    if not border(place):
        return set()
    return {(i % width, i // width) for i, word in enumerate(place.get('cells') or ()) if _tile(place, word)}
