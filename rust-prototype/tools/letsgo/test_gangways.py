"""A ferry gangway is no building (birth-island-looks-broken-floating-roofs): FireRed's MAP_<ISLAND>_HARBOR is entered by a south arrow warp from
the island's pier, so the warp is no door and world_fit.entries gives it no entry; no building stands on the pier. world.json is the game's made data."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import register_areas  # noqa: E402
import world_fit  # noqa: E402

# FireRed's south arrow warp, metatile_behaviors.h:77 (MB_SOUTH_ARROW_WARP 0x65): the pier's end the boat is boarded from.
SOUTH_ARROW_WARP = 0x65
LAYOUT = world_fit.ISLAND_HARBOR_TILESET


def gangway_warps(maps):
    """[(map id, warp)] of every warp of an outdoor map into a map of LAYOUT_ISLAND_HARBOR (its tileset)."""
    return [(mid, w) for mid, fm in maps.items() if not fm.get('indoor') for w in fm['warps'] if LAYOUT in maps[w['map']]['tilesets']]


def test_every_gangway_is_a_south_arrow_warp_on_the_islands_pier_and_none_is_an_entry():
    maps = register_areas.world()
    found = gangway_warps(maps)
    assert {mid for mid, _ in found} == {'one_island', 'two_island', 'three_isle_port', 'four_island', 'five_island', 'six_island',
                                         'seven_island', 'navel_rock_exterior', 'birth_island_exterior'}
    for mid, w in found:
        fm = maps[mid]
        x, z = w['at']
        assert fm['behaviors'][z * len(fm['tiles'][0]) + x] == SOUTH_ARROW_WARP, (mid, w)
        assert w['map'] not in {e['map'] for e in world_fit.entries(fm, maps)}, (mid, w)


def test_the_piers_take_no_entry_and_the_islands_houses_keep_theirs():
    maps = register_areas.world()
    kinds = lambda mid: [(e['map'], e['kind']) for e in world_fit.entries(maps[mid], maps)]
    # Birth Island has nothing to enter but the pier (its harbour warp was an entry before the fix); Navel Rock has its cave door, a mouth (V10, BUG-ba8e76dc).
    assert kinds('birth_island_exterior') == []
    assert kinds('navel_rock_exterior') == [('navel_rock_1f', 'cave')]
    # One Island: the Pokemon Center and its two houses are entries; the harbour (its pier) is not.
    assert kinds('one_island') == [('one_island_center', 'pc'), ('one_island_house1', 'house'), ('one_island_house2', 'house')]
