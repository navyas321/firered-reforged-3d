"""SV-1, SV-2, SV-6, SV-7 (design/SEVII-look-by-rule.md): which Sevii maps the rules make, their donor, their sky, and how each
warp is drawn. Hand-made maps, pure Python: no game file is read.
usage: python test_stand_in.py   (or pytest)
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import stand_in  # noqa: E402


def made(rows, tileset, kind='MAP_TYPE_UNDERGROUND', section='MAPSEC_LOST_CAVE', warps=(), behaviors=None, indoor=False):
    w = len(rows[0])
    beh = behaviors or [0] * (w * len(rows))
    return dict(id='m', tiles=rows, behaviors=beh, map_type=kind, region_section=section, indoor=indoor,
                tilesets=['primary/general', tileset], warps=[dict(at=list(a), map='x') for a in warps])


def test_only_sevii_maps_outside_rooms_are_made():
    assert stand_in.is_sevii(made(['.'], 'secondary/cave'))
    assert not stand_in.is_sevii(made(['.'], 'secondary/cave', section='MAPSEC_CERULEAN_CAVE'))     # Kanto's own piece
    assert not stand_in.is_sevii(made(['.'], 'secondary/mart', kind='MAP_TYPE_INDOOR', indoor=True))


def test_a_map_takes_its_donor_by_tileset_and_an_unknown_tileset_stops_the_import():
    assert stand_in.donor(made(['.'], 'secondary/mt_ember')) == ('r023d01', 'r023d0101_00')
    assert stand_in.donor(made(['.'], 'secondary/sevii_islands_45', kind='MAP_TYPE_ROUTE')) == ('area02', 'town009_00')
    try:
        stand_in.donor(made(['.'], 'secondary/trainer_tower', kind='MAP_TYPE_ROUTE'))
    except stand_in.SeviiError as e:
        assert 'secondary/trainer_tower' in str(e)
    else:
        raise AssertionError('an unknown tileset must stop the import')


def test_the_sky_comes_from_the_tileset_not_the_map_type():
    # Mt. Ember's summit: MAP_TYPE_UNDERGROUND on the outdoor tileset
    assert stand_in.has_sky(made(['.'], 'secondary/sevii_islands_123', kind='MAP_TYPE_UNDERGROUND'))
    assert not stand_in.has_sky(made(['.'], 'secondary/mt_ember', kind='MAP_TYPE_UNDERGROUND'))


def test_each_warp_is_drawn_by_its_behaviour():
    rows = ['.....', '.....']
    beh = [stand_in.MB_LADDER, 0x65, stand_in.MB_FALL_WARP, stand_in.MB_CAVE_DOOR, 0x69] + [0] * 5
    cave = made(rows, 'secondary/cave', warps=[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)], behaviors=beh)
    looks = stand_in.warp_looks(cave)
    assert looks[(0, 0)] == ('ladder', None)
    assert looks[(1, 0)] == ('arrow', (0, 1))          # MB_SOUTH_ARROW_WARP: the wall stays open on the south side
    assert looks[(2, 0)] == ('hole', None)
    assert looks[(3, 0)] == ('opening', None)          # a cave door inside a cave is an opening in its wall
    assert looks[(4, 0)] == ('entry', None)
    outside = made(rows, 'secondary/sevii_islands_67', kind='MAP_TYPE_ROUTE', warps=[(3, 0)], behaviors=beh)
    assert stand_in.warp_looks(outside)[(3, 0)] == ('mouth', None)    # under the sky it is a cave mouth


if __name__ == '__main__':
    for name, f in list(globals().items()):
        if name.startswith('test_'):
            f()
    print('ok')
