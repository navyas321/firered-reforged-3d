"""RC-3b (BUG-cf3f1557, BUG-66a5e4aa): where a room would draw no piece of a kind (none found, or a piece RC-19 leaves out), the other rooms
of its own building (the other models of its Let's Go folder) are looked in first. Silph Co.'s floors share one folder, t011r04, which RC-3's places left out whole: 2F to 8F,
10F and 11F left their telephone out (their own phones stand on Let's Go's grouped desks, which the import takes for no base), while
9F's phone on its table fits their two cells. The first test needs no game files; the others make Silph Co. 3F and the Rocket Warehouse
from your own Let's Go files (FIRERED_LETSGO_ROMFS), else they are skipped.
usage: python tools/letsgo/test_room_own_building.py"""
import json
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def test_the_rooms_own_building_is_a_place_before_anywhere_and_holds_its_other_floors():
    folders = ['t007r01', 't011r04', 'r012g01', 't001pc01']
    models = {'t007r01': ['t007r01/t007r0101_00', 't007r01/t007r0103_00'], 't011r04': ['t011r04/t011r0402_00', 't011r04/t011r0403_00', 't011r04/t011r0409_00'],
              'r012g01': ['r012g01/r012g0101_00'], 't001pc01': ['t001pc01/t001pc01_00']}
    room = {'map': 'SilphCo_3F', 'letsgo': 't011r04/t011r0403_00', 'building': 'house'}
    places = rooms.search_places(room, 't011r04', folders, ['buildmodel/kairiki_rock'], lambda f: models[f])
    # borrowed-furn-a (BUG-00b2c402), changed on purpose: the own building is searched before 'anywhere', so a room draws its own building's piece, not another building's
    assert [p for p, _ in places] == ['own room', 'field kit', 'same kind of building', 'own building', 'anywhere']
    got = dict(places)
    assert got['own room'] == ['t011r04/t011r0403_00']
    assert got['field kit'] == ['buildmodel/kairiki_rock']
    assert got['same kind of building'] == models['t007r01'], 'the other houses, never the own folder'
    assert got['anywhere'] == models['r012g01'] + models['t001pc01']
    assert got['own building'] == ['t011r04/t011r0402_00', 't011r04/t011r0409_00'], 'the other floors of the building, never the room itself'
    assert not any(k.startswith('t011r04/') for p, keys in places[1:3] + places[4:] for k in keys), 'RC-3 kept the own folder out of every other place'


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_silph_co_3f_takes_a_telephone_of_its_own_building_instead_of_leaving_it_out(tmp_path):
    assert not rooms.ONLY, 'FR3D_ONLY_ROOMS is not set for the tests'
    row = next(r for r in json.load(open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8'))['rooms'] if r['map'] == 'SilphCo_3F')
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    phone = made['rooms']['SilphCo_3F']['pieces']['telephone']
    assert ('SilphCo_3F', 'telephone') not in made['unbound'], 'the telephone is left out (RC-19): %s' % phone.get('found')
    assert 'unbound' not in phone, phone
    assert phone['found'].startswith('own building'), phone['found']
    assert phone['source'].startswith('t011r04/') and not phone['source'].startswith(row['letsgo']), phone['source']
    assert os.path.exists(os.path.join(str(tmp_path / 'out'), phone['path'][len('letsgo/'):]))


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_the_rocket_warehouse_takes_a_shutter_of_its_own_building(tmp_path):
    """BUG-66a5e4aa: the Rocket Warehouse is dressed by Silph Co. 1F's model, which holds no shutter, and every other building's shutter is
    too wide for its one cell (RC-11b), so the kind had no piece and its cells showed blocks. The other Silph Co. floors' shutters, 1.09 wide,
    fit it."""
    assert not rooms.ONLY, 'FR3D_ONLY_ROOMS is not set for the tests'
    row = next(r for r in json.load(open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8'))['rooms'] if r['map'] == 'FiveIsland_RocketWarehouse')
    run = rooms.RoomRun(ROMFS, str(tmp_path / 'out'), PROTO, str(tmp_path / 'work'))
    made = rooms.make_rooms(run, [row], log=lambda *a: None)
    shutter = made['rooms']['FiveIsland_RocketWarehouse']['pieces'].get('shutter')
    assert shutter, 'the warehouse has no shutter piece'
    assert shutter['found'].startswith('own building') and shutter['source'].startswith('t011r04/'), shutter
    assert shutter['size'][0] <= 1.0 / 0.75, 'a shutter within a quarter of its one cell (RC-11b): %s' % shutter['size']


if __name__ == '__main__':
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
