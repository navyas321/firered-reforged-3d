"""2.0.0, the world's reader: a zone's spots from placement rows (world/spots.py) and the whole reading end to end on a made-up
Let's Go folder (world/read.py)."""
import json
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from world import madeup, read, source, spots  # noqa: E402


def row(x, z, strings=(), yaw=0.0, size=None, turn=0.0, scale=(1.0, 1.0, 1.0)):
    return dict(at=(x, 0.0, z), yaw=yaw, scale=scale, strings=list(strings), size=size, turn=turn)


def test_a_spot_has_its_cell_its_place_and_what_its_kind_adds():
    lists = {1: [row(1150, 250, ['speak01'], yaw=90)], 17: [row(1050, 50)], 14: [row(1200, 100, size=(200, 100))],
             2: [row(1350, 350, ['bin/a/made_tree.gfbmdl', 'x.gfbanmcfg'], yaw=180, scale=(2.0, 2.0, 2.0))]}
    out = {s['id']: s for s in spots.spots('z', lists, [10, 0], 4, 4)}
    assert out['z:person:0'] == dict(id='z:person:0', kind='person', cell=[1, 2], at=[1.5, 0.0, 2.5], facing='east', pose='speak01')
    assert out['z:a:0']['cell'] == [0, 0] and 'facing' not in out['z:a:0']
    assert out['z:step:0']['cells'] == [[1, 0], [2, 0], [1, 1], [2, 1]] or out['z:step:0']['cells'] == [[1, 0], [2, 0]]
    assert out['z:object:0']['model'] == 'made_tree.gfbmdl' and out['z:object:0']['turn'] == 180 and out['z:object:0']['scale'] == [2.0] * 3


def test_where_a_pokemon_is_met_flying_no_plant_stands():
    """BUG-29b02d90, Route 24's flower bed in the air: a plant row that names sky_enc.gfbcol is a place met flying, five cells up, with a model
    Let's Go does not show. It was stood there as flowers. The rows round it keep their numbers."""
    bed, sky = 'bin/field/model/buildmodel/flowers04.gfbmdl', 'bin/field/model/buildmodel/sky_enc.gfbcol'
    lists = {5: [row(1150, 250, [sky, bed]), row(1250, 250, [bed])]}
    assert [s['id'] for s in spots.spots('z', lists, [10, 0], 4, 4)] == ['z:plant:1']


def test_an_id_counts_the_rows_left_out_so_it_stays():
    lists = {1: [None, row(9950, 50), row(1050, 50)]}
    assert [s['id'] for s in spots.spots('z', lists, [10, 0], 4, 4)] == ['z:person:2']


def test_a_step_box_covers_the_cells_it_holds_the_middle_of():
    assert spots.covered((2.0, 0.5), (2.0, 0.5), 0) == [[1, 0], [2, 0]]
    assert spots.covered((2.0, 0.5), (2.0, 0.5), 90) == [[2, -1], [2, 0], [2, 1]], 'turned'


def test_a_patch_of_tall_grass_is_scaled_turned_and_put_where_its_row_says():
    mesh = [('any', np.array([[[0, 0, 0], [100, 0, 0], [0, 0, 200]]], float))]
    lists = {5: [row(1000, 500, ['made_enc01.gfbcol', 'enc.gfbmdl'], yaw=90, scale=(2.0, 1.0, 1.0)), row(0, 0, ['flowers.gfbmdl']),
                 row(0, 0, ['sky_enc.gfbcol'])]}
    out = spots.patches(lists, [0, 0], lambda name: mesh)
    assert len(out) == 1
    assert np.allclose(out[0], [[1000, 0, 500], [1000, 0, 300], [1200, 0, 500]])


def square(x0, z0, x1, z1):
    return [('col_ground', madeup.quad(x0, z0, x1, z1))]


def house(x0, z0, x1, z1):
    c = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    out = []
    for (ax, az), (bx, bz) in zip(c, c[1:] + c[:1]):
        out += [[(ax, -100, az), (bx, -100, bz), (bx, 100, bz)], [(ax, -100, az), (bx, 100, bz), (ax, 100, az)]]
    return [('col_sky', out)]


def made(tmp_path, strings=()):
    town = dict(folder='area01', box=(1000, 0, 1600, 600), floor=square(1000, 0, 1600, 600), walls=house(1100, 100, 1400, 270),
                lists={4: [madeup.warp(1250, 270, 'indoor', (250, 350), size=(100, 50), face=180, strings=strings)],
                       1: [madeup.row(1550, 550, yaw=180)],
                       5: [madeup.row(1100, 400, ['made_enc01.gfbcol', 'enc.gfbmdl'])]})
    indoor = dict(folder='h01', room=True, box=(0, 0, 500, 500), floor=square(0, 0, 500, 400), walls=house(0, 0, 500, 400),
                  lists={4: [madeup.warp(250, 400, 'town', (1250, 350))], 24: [madeup.row(150, 150, yaw=180)],
                         14: [madeup.row(100, 100, box=(200, 100))], 17: [madeup.row(450, 50, spot=(50, 100))]})
    root = madeup.romfs(str(tmp_path / 'lg'), {'town': town, 'indoor': indoor},
                        shared={'made_enc01.gfbcol': madeup.collision([('any', madeup.quad(-100, -100, 100, 100))])})
    madeup.lights(root)
    return root


def test_a_made_up_folder_is_read_to_the_files_of_the_form(tmp_path):
    out = str(tmp_path / 'out')
    index = read.make(made(tmp_path), out, ['town', 'indoor'], say=lambda m: None, start='indoor')

    def load(*parts):
        with open(os.path.join(out, *parts), encoding='utf-8') as f:
            return json.load(f)

    assert load('index.json') == index
    assert index['zones'] == ['town', 'indoor'] and index['areas'] == {'area01': ['town'], 'h01': ['indoor']}
    town, indoor = load('zones', 'town.json'), load('zones', 'indoor.json')
    assert town['kind'] == 'route' or town['kind'] == 'town'
    assert town['cells'] == ['......', '.###..', '.###..', '......', '......', '......']
    assert town['grass'] == [[0, 3], [0, 4], [1, 3], [1, 4]]
    assert town['doors'] == [{'id': 'town:door:0', 'cells': [[2, 3]], 'dir': 'north', 'to': 'indoor', 'arrive': [2, 3], 'face': 'north'}]
    assert indoor['doors'][0]['dir'] == 'south' and indoor['doors'][0]['cells'] == [[2, 3]] and indoor['doors'][0]['arrive'] == [2, 3]
    assert [s['kind'] for s in indoor['spots']] == ['step', 'a', 'heal'] or [s['kind'] for s in indoor['spots']] == ['a', 'step', 'heal']
    assert indoor['cells'][4] == '     ' and indoor['light'] == 'room' and indoor['source'] == {'room': 'h01/indoor_00'}
    assert index['start']['zone'] == 'indoor' and indoor['cells'][index['start']['cell'][1]][index['start']['cell'][0]] == '.'
    assert load('lights.json')['sets']['room']['shadow'] == {'color': [1.0, 1.0, 1.0], 'toward': [0.0, -1.0, 0.0]}
    for zone in (town, indoor):   # each zone says its light set's directions as numbers, for the game's one sun
        of_set = load('lights.json')['sets'][zone['light']]
        assert zone['toward'] == {'directed': [d['toward'] for d in of_set['directed']], 'shadow': of_set['shadow']['toward']}
        assert len(zone['cells']) == zone['height'] and all(len(r) == zone['width'] for r in zone['cells'] + zone['floor'])


def test_a_long_zone_takes_the_floor_of_the_packs_that_carry_its_name_and_are_no_zone(tmp_path):
    road = dict(folder='area01', box=(0, 0, 200, 400), floor=square(0, 0, 200, 200))
    other = dict(folder='area01', box=(200, 0, 400, 400), floor=square(200, 0, 400, 400))
    root = madeup.romfs(str(tmp_path), {'road': road, 'road_3': other})
    with open(os.path.join(root, 'bin', 'archive', 'field', 'area01', 'road_2_00.gfpak'), 'wb') as f:
        f.write(madeup.pack([madeup.collision(square(0, 200, 200, 400))]))
    _, where = source.locate(root, 'road')
    assert where == {'pack': 'area01/road_00', 'more': ['area01/road_2_00']}, 'road_3 is a zone of its own'
    floor, _ = source.collision(root, 'road', where)
    assert max(float(t[:, :, 2].max()) for _, t in floor) == 400


def test_a_moving_floors_tile_keeps_its_way_and_sort():
    tile = dict(row(1150, 250), way=3, type=1)
    out = spots.spots('z', {26: [tile]}, [10, 0], 4, 4)
    assert out == [dict(id='z:mover:0', kind='mover', cell=[1, 2], at=[1.5, 0.0, 2.5], way=3, type=1)]


def test_a_warp_pad_is_read_as_a_warp(tmp_path):
    def pad(x, z, to, arrive):
        return {0: {0: madeup.place(x, z), 2: madeup.U64(madeup.code(to)), 3: madeup.F(arrive[0]), 5: madeup.F(arrive[1]),
                    8: {6: madeup.F(50), 8: madeup.F(50)}}}

    room = dict(folder='h01', room=True, box=(0, 0, 400, 400), lists={25: [pad(150, 250, 'room', (350, 350))]})
    root = madeup.romfs(str(tmp_path), {'room': room})
    assert source.warps(root)['room'] == [dict(at=(150.0, 250.0), yaw=0.0, size=(50.0, 50.0), to='room', arrive=(350.0, 350.0), face=0.0)]


def test_reading_some_zones_gives_the_files_the_whole_reading_gives_them(tmp_path):
    root = made(tmp_path)
    for out, wanted in (('all', ['town', 'indoor']), ('one', ['indoor'])):
        read.make(root, str(tmp_path / out), wanted, say=lambda m: None, start='indoor')

    def load(out):
        with open(tmp_path / out / 'zones' / 'indoor.json', encoding='utf-8') as f:
            return json.load(f)

    whole, alone = load('all'), load('one')
    assert alone['doors'] == [] and whole['doors'], 'a door to a zone that is not written is left out'
    assert dict(alone, doors=whole['doors']) == whole, 'all else is the same, whatever was asked for'
    assert not (tmp_path / 'one' / 'zones' / 'town.json').exists()


def test_a_zone_read_alone_still_has_the_floor_that_lies_in_its_neighbours_pack(tmp_path):
    west = dict(folder='area01', box=(0, 0, 400, 200), floor=square(0, 0, 200, 200),
                lists={4: [madeup.warp(150, 150, 'west', (50, 50))]})
    east = dict(folder='area01', box=(400, 0, 600, 200), floor=square(200, 0, 600, 200))
    root = madeup.romfs(str(tmp_path / 'lg'), {'west': west, 'east': east})
    madeup.lights(root)
    read.make(root, str(tmp_path / 'out'), ['west'], say=lambda m: None, start='west')
    with open(tmp_path / 'out' / 'zones' / 'west.json', encoding='utf-8') as f:
        assert json.load(f)['cells'] == ['....', '....']


def test_a_record_whose_own_numbers_look_like_scales_is_not_taken_for_the_transform(tmp_path):
    record = {0: madeup.place(250, 150, 52), 6: madeup.F(50), 7: madeup.F(40), 8: madeup.F(100)}
    room = dict(folder='h01', room=True, box=(0, 0, 400, 400), lists={1: [{0: record}, {0: {0: madeup.place(0, 0)}}]})
    root = madeup.romfs(str(tmp_path), {'room': room})
    (_, b, rec), = source.records(root)
    out = source.rows(b, rec, 1)
    assert out[0]['at'] == (250.0, 52.0, 150.0)
    assert out[1] is None, 'a row at the very zero of the files stands nowhere'


def test_the_spot_of_a_patch_of_tall_grass_names_every_cell_its_grass_covers(tmp_path):
    out = str(tmp_path / 'out')
    read.make(made(tmp_path), out, ['town', 'indoor'], say=lambda m: None, start='indoor')
    with open(os.path.join(out, 'zones', 'town.json'), encoding='utf-8') as f:
        town = json.load(f)
    plant, = [s for s in town['spots'] if s['kind'] == 'plant']
    assert plant['model'] == 'enc.gfbmdl' and plant['cells'] == town['grass'] and len(plant['cells']) == 4


def test_a_door_names_the_leaf_its_warp_s_row_names(tmp_path):
    root = made(tmp_path, strings=['made_door01.gfbmdl', 'made_door01.gfbanmcfg'])
    out = str(tmp_path / 'out')
    read.make(root, out, ['town', 'indoor'], say=lambda m: None, start='indoor')

    def doors(name):
        with open(os.path.join(out, 'zones', name + '.json'), encoding='utf-8') as f:
            return json.load(f)['doors']

    assert doors('town')[0]['leaf'] == {'model': 'made_door01.gfbmdl', 'at': [2.5, 0.0, 2.7], 'turn': 0.0}      # in this zone's cells
    assert 'leaf' not in doors('indoor')[0]


def test_a_mover_keeps_its_box_in_cells():
    """Seafoam's currents are boxes of several cells: the box, half each way, is kept beside the way."""
    stream, arrow = dict(row(1150, 250), way=1, type=1, half=(300.0, 180.0)), dict(row(1250, 250), way=3, type=0, half=(50.0, 50.0))
    out = spots.spots('z', {26: [stream, arrow]}, [10, 0], 4, 4)
    assert [s['half'] for s in out] == [[3.0, 1.8], [0.5, 0.5]]


def test_a_seated_person_s_row_names_the_model_let_s_go_s_table_gives_their_hash():
    """The gym stands are drawn from this: the row holds a hash, chara_model_data.bin the model."""
    row = {'at': (100.0, 0.0, 100.0), 'yaw': 90.0, 'scale': (1, 1, 1), 'strings': ['chairwait01'], 'mark': None, 'who': (1, 77)}
    standing = dict(row, strings=['speak01'])
    got = spots.spots('z', {1: [row, standing]}, (0, 0), 10, 10, models={77: 'tr0028_02_miniskirt'})
    assert [s.get('sits') for s in got] == ['tr0028_02_miniskirt', None] and not any('model' in s for s in got)
    assert spots.spots('z', {1: [row]}, (0, 0), 10, 10)[0].get('sits') is None


def test_the_table_of_people_gives_each_hash_the_model_named_before_it(tmp_path):
    import struct
    table = tmp_path / 'bin' / 'chara' / 'table'
    table.mkdir(parents=True)
    record = lambda path, name: path.encode() + b'\0' * 8 + struct.pack('<QQ', source.PERSON_SORT, name)
    (table / 'chara_model_data.bin').write_bytes(record('bin/chara/data/tr/tr0027_02_shortpants/mdl/tr0027_02.gfbmdl', 5) + record('bin/chara/data/tr/tr0065_00_oldf/mdl/tr0065_00.gfbmdl', 9))
    assert source.person_models(str(tmp_path)) == {5: 'tr0027_02_shortpants', 9: 'tr0065_00_oldf'}
    assert source.person_models(str(tmp_path / 'none')) == {}
