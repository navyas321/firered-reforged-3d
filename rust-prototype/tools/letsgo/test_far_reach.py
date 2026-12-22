"""F4 of the far land design (BUG-7ea60fd9): an outdoor map's height file says how far Let's Go's land goes past each edge, at what height, and which lawn the map
wears, so that the game's far ground joins it. The pass run to its end on a made-up map, no game file."""
import json

from PIL import Image

import far_reach
import stand_in


def test_the_lawn_past_the_west_edge_is_measured_row_by_row_to_its_end_across_a_ledge(tmp_path):
    pic = str(tmp_path / 'lawn.png')
    Image.new('RGB', (8, 8), (60, 170, 60)).save(pic)

    def quad(x0, x1, y):
        return [(x0, y, -0.5), (x0, y, 2.5), (x1, y, 2.5), (x1, y, -0.5)]
    stand_in.write_faces(str(tmp_path / 'a.glb'), dict(floor_grass01=[quad(-5.75, -3.0, 0.5), quad(-3.0, 3.5, 1.0)]), dict(floor_grass01=pic), dict(floor_grass01=1.0))
    fm = dict(id='a', map_type='MAP_TYPE_ROUTE', tiles=['....'] * 3)
    json.dump(dict(res=1, width=4, height=3, grid=[[1.0] * 4] * 3), open(tmp_path / 'a_height.json', 'w'))
    json.dump({'a': dict(scenes=[dict(path='letsgo/a.glb')])}, open(tmp_path / 'scenery.json', 'w'))
    far_reach.run(str(tmp_path), None, dict(a=fm), log=lambda s: None)
    got = json.load(open(tmp_path / 'a_height.json'))
    assert got['land_reach']['west'] == [[5.25, 0.5]] * 3
    assert 'east' not in got['land_reach'] and 'north' not in got['land_reach'], 'an edge with no land past it has no key'
    assert got['lawn'] == dict(file='a.glb', material='sevii_floor_grass01', index=0, rate=1.0), "the game asks for the picture by the material's number and lays it at the same rate"
    before = open(tmp_path / 'a_height.json').read()
    far_reach.run(str(tmp_path), None, dict(a=fm), log=lambda s: None)
    assert open(tmp_path / 'a_height.json').read() == before


def test_a_room_and_a_map_with_no_land_past_it_stay_as_they_are(tmp_path):
    json.dump(dict(res=1, width=1, height=1, grid=[[0.0]]), open(tmp_path / 'b_height.json', 'w'))
    json.dump({'b': dict(scenes=[])}, open(tmp_path / 'scenery.json', 'w'))
    before = open(tmp_path / 'b_height.json').read()
    for kind in ('MAP_TYPE_INDOOR', 'MAP_TYPE_ROUTE'):
        far_reach.run(str(tmp_path), None, dict(b=dict(id='b', map_type=kind, tiles=['.'])), log=lambda s: None)
    assert open(tmp_path / 'b_height.json').read() == before
