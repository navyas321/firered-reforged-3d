"""F4 of the far land design (BUG-7ea60fd9): an outdoor map's height file says how far Let's Go's land goes past each edge, at what height, and which lawn the map
wears, so that the game's far ground joins it. The pass run to its end on a made-up map, no game file."""
import json
import struct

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


def test_the_lawns_number_is_found_when_its_name_carries_a_part_after_a_bar(tmp_path):
    pic = str(tmp_path / 'lawn.png')
    Image.new('RGB', (8, 8), (60, 170, 60)).save(pic)
    glb = str(tmp_path / 'c.glb')
    stand_in.write_faces(glb, dict(floor_grass01=[[(-3.0, 1.0, -0.5), (-3.0, 1.0, 0.5), (0.5, 1.0, 0.5), (0.5, 1.0, -0.5)]]), dict(floor_grass01=pic), dict(floor_grass01=1.0))
    with open(glb, 'rb') as f:
        data = f.read()
    n = struct.unpack('<I', data[12:16])[0]
    j = json.loads(data[20:20 + n])
    j['materials'][0]['name'] += '|tufts'
    text = json.dumps(j).encode()
    text += b' ' * (-len(text) % 4)
    with open(glb, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 12 + 8 + len(text) + len(data) - 20 - n) + struct.pack('<I4s', len(text), b'JSON') + text + data[20 + n:])
    reach, lawn = far_reach.measure([glb], 1, 1)
    assert lawn == dict(file='c.glb', material='sevii_floor_grass01', index=0, rate=1.0) and reach['west'][0][0] == 2.5


def test_the_maps_are_measured_by_the_pool_and_the_files_do_not_depend_on_the_order_they_end_in(tmp_path, monkeypatch):
    """water pass: the far reach ran one map after another in one process (104 s of a whole run's maps). The pool measures; the run writes in the folder's order."""
    import par
    pic = str(tmp_path / 'lawn.png')
    Image.new('RGB', (8, 8), (60, 170, 60)).save(pic)
    maps, manifest = {}, {}

    def folder(name):
        out = tmp_path / name
        out.mkdir()
        for k, mid in enumerate(('a', 'b', 'c')):
            stand_in.write_faces(str(out / (mid + '.glb')), dict(floor_grass01=[[(-2.0 - k, 1.0, -0.5), (-2.0 - k, 1.0, 0.5), (0.5, 1.0, 0.5), (0.5, 1.0, -0.5)]]),
                                 dict(floor_grass01=pic), dict(floor_grass01=1.0))
            maps[mid] = dict(id=mid, map_type='MAP_TYPE_ROUTE', tiles=['.'])
            manifest[mid] = dict(scenes=[dict(path='letsgo/%s.glb' % mid)])
            json.dump(dict(res=1, width=1, height=1, grid=[[1.0]]), open(out / (mid + '_height.json'), 'w'))
        json.dump(manifest, open(out / 'scenery.json', 'w'))
        return out

    def run(out):
        said = []
        far_reach.run(str(out), None, maps, log=said.append)
        return said, [(out / (m + '_height.json')).read_bytes() for m in 'abc']
    pooled = run(folder('pooled'))
    asked = []

    def backwards(func, units, **how):
        asked.append(how.get('memory'))
        got = [func(u) for u in reversed(units)]
        return got[::-1]
    monkeypatch.setattr(par, 'run_ordered', backwards)
    assert run(folder('backwards')) == pooled
    assert asked == [True], 'the maps go to the pool, each held to its memory figure'
    assert [line.split(':')[0] for line in pooled[0]] == ['a', 'b', 'c']


def test_the_lawns_rate_is_read_from_the_lawns_own_faces_alone(tmp_path):
    """water step: the file measured a moment before was decoded whole a second time for one material's picture rate (2.5 of 4.6 s on the largest map)."""
    pic = str(tmp_path / 'lawn.png')
    Image.new('RGB', (8, 8), (60, 170, 60)).save(pic)
    glb = str(tmp_path / 'd.glb')
    quad = [(0.0, 1.0, 0.0), (0.0, 1.0, 1.0), (1.0, 1.0, 1.0), (1.0, 1.0, 0.0)]
    stand_in.write_faces(glb, dict(floor_grass01=[quad], floor_rock01=[quad]), dict(floor_grass01=pic, floor_rock01=pic), dict(floor_grass01=1.0, floor_rock01=1.0))
    lawn = 'sevii_floor_grass01'
    alone = stand_in.glb_faces(glb, only=lawn)
    assert alone and alone == [f for f in stand_in.glb_faces(glb) if f[0] == lawn]
    assert far_reach.worn(glb, lawn) == dict(file='d.glb', material=lawn, index=far_reach.worn(glb, lawn)['index'], rate=1.0)
