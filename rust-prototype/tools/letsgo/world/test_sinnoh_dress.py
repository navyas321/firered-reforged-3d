"""The second dress of one kind of place, on a made-up Brilliant Diamond room: no game files."""
import json
import os
import struct
import sys

import pytest
from PIL import Image

import made_ground
import made_tiled
import make_zone
import sinnoh_dress
from test_make_zone import box_of

sys.path.append(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'layers'))
import dress2  # noqa: E402

FLAT = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]


def plate(x0, x1, y, z0, z1):
    """A flat quad as bdsp_place.surfaces gives it (x mirrored)."""
    return dict(positions=[(-x0, y, z0), (-x1, y, z0), (-x1, y, z1), (-x0, y, z1)], normals=[(0, 1, 0)] * 4, uvs=[(0, 0)] * 4,
                triangles=[[(0, 1, 2), (0, 2, 3)]])


def piece(name, mesh, at=(0, 0, 0)):
    world = [row[:] for row in FLAT]
    for i in range(3):
        world[i][3] = at[i]
    return dict(name=name, world=world, mesh=mesh, materials=[dict(name='m_' + name, pictures={'_MainTex': 7, '_Normal': 8})])


MESHES = {1: plate(-3, 3, 0.5, -2, 2), 2: plate(-4, 4, 2.0, -3, -2), 3: plate(-0.4, 0.4, 0.5, -0.4, 0.4)}


def made(tmp_path, cells, pieces):
    (tmp_path / 'zones').mkdir(exist_ok=True)
    (tmp_path / 'layers').mkdir(exist_ok=True)
    zone = dict(zone='chamber', origin=[0, 0], width=len(cells[0]), height=len(cells), cells=cells)
    (tmp_path / 'zones' / 'chamber.json').write_text(json.dumps(zone))
    (tmp_path / 'layers' / 'chamber.json').write_text(json.dumps(dict(dress2=dict(set='ruin_room', grade='A'))))
    said = []
    done = sinnoh_dress.make(str(tmp_path), 'chamber', lambda bundle: (pieces, MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255))), said.append)
    return done, said, zone


def test_a_chamber_wears_one_sinnoh_room_with_its_floor_under_the_walked_cells(tmp_path):
    cells = ['######', '#....#', '#....#', '######']
    rock = piece('P_C_001_Rock_05', 3, at=(0.5, 0, 0.5))                # over a walked cell: it is left out
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2), piece('P_D_004_Stair_01', 3), rock]
    done, said, zone = made(tmp_path, cells, pieces)
    assert done, said
    box, names = box_of(tmp_path / 'models' / 'chamber.glb')
    assert sorted(names) == ['m_P_D_004_Floor_01_1F_02', 'm_P_D_004_Wall_01_1F_02']      # no stair built for short people, no rock in the way
    assert abs(box[0] - -1.0) < 1e-4 and abs(box[1] - 7.0) < 1e-4                        # the room's middle on the walked cells' middle
    assert any('Rock' in line for line in said)
    assert json.loads((tmp_path / 'zones' / 'chamber.json').read_text()) == zone


def test_a_room_smaller_than_the_plan_gives_its_floor_to_the_plan_s_own_shape(tmp_path):
    """Grade B (plan-bdsp section 2): FireRed's chambers are 21 x 14 walked cells, the Sinnoh room has 11 open squares."""
    cells = ['#' * 12] + ['#' + '.' * 10 + '#'] * 2 + ['#' * 12]
    done, said, _ = made(tmp_path, cells, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)])
    assert done and any('does not fit' in line for line in said)
    box, names = box_of(tmp_path / 'models' / 'chamber.glb')
    assert names == ['m_P_D_004_Floor_01_1F_02']
    assert abs(box[0] - 1.0) < 1e-4 and abs(box[1] - 11.0) < 1e-4      # the plan's own shape, not the room's


def test_turnback_cave_dresses_a_lost_cave_on_its_own_shape_with_the_layer_pictures(tmp_path):
    """Grade B never takes the room whole, though it would fit; Sinnoh's floor and walls bind only their second layer's picture."""
    def layered(name, mesh):
        p = piece(name, mesh)
        p['materials'] = [dict(name='m_' + name, pictures={'_LayerTex': 9, '_LayerBumpTex': 8})]
        return p
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    cells = ['#####', '#..##', '#####']
    (tmp_path / 'zones' / 'lost.json').write_text(json.dumps(dict(zone='lost', origin=[0, 0], width=5, height=3, cells=cells)))
    (tmp_path / 'layers' / 'lost.json').write_text(json.dumps(dict(dress2=dict(set='turnback', grade='B'))))
    asked, said = [], []
    scene = lambda bundle: (asked.append(bundle) or ([layered('P_D_021_Floor_02', 1), layered('P_D_021_Wall_01', 2), layered('P_D_004_Stair_01', 3)],
                                                    MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (p, 0, 0, 255))))
    assert sinnoh_dress.make(str(tmp_path), 'lost', scene, said.append), said
    box, names = box_of(tmp_path / 'models' / 'lost.glb')
    assert asked == ['prefab_map/d17r0102'] and names == ['m_P_D_021_Floor_02']
    assert abs(box[0] - 1.0) < 1e-4 and abs(box[1] - 3.0) < 1e-4      # the plan's own open cells, not the room's 8


def test_every_set_the_layers_name_has_its_bundle():
    assert {pieces for _, pieces, _ in dress2.RULES} - set(sinnoh_dress.SETS) == set()


def test_the_villa_s_house_front_stands_on_the_door_that_leads_into_it(tmp_path):
    """The layer marks the house's inside; the front stands outside, on FireRed's door cell, and on no walked cell."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    cells = ['########', '########', '########', '###.####', '........']      # the door cell is (3, 3), the house's rows above and on it
    door = dict(id='isle:door:0', cells=[[3, 3]], to='isle_house', dir=None)
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(dict(zone='isle', origin=[0, 0], width=8, height=5, cells=cells, doors=[door])))
    (tmp_path / 'layers' / 'isle.json').write_text('{}')
    (tmp_path / 'zones' / 'isle_house.json').write_text(json.dumps(dict(zone='isle_house', origin=[0, 0], width=1, height=1, cells=['.'])))
    (tmp_path / 'layers' / 'isle_house.json').write_text(json.dumps(dict(dress2=dict(set='villa', grade='C'))))
    # the house as Sinnoh's mesh has it: 4 squares wide from its own x 0, 3 deep behind z 0, its door in the second square
    front = plate(-4, 0, 2.0, -3, 0)      # (plate mirrors x: the mesh's surfaces run 0..4)
    house = piece('P_D_014_House_01', 1, at=(-815, 1, 470))      # where its own area stands it: not ours
    (tmp_path / 'models').mkdir()
    rows = [dict(model='pieces/lg_house.glb', at=[3.5, 0.0, 3.55], turn=0, scale=[1, 1, 1], house='isle:door:0'),
            dict(model='pieces/leaf.glb', at=[3.88, 0.0, 3.0], turn=0, scale=[1, 1, 1], door='isle:door:0')]
    (tmp_path / 'models' / 'isle.json').write_text(json.dumps(dict(pieces=rows)))
    asked, said = [], []
    scene = lambda bundle: (asked.append(bundle) or ([house], lambda mesh: front, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255))))
    assert sinnoh_dress.make(str(tmp_path), 'isle', scene, said.append), said
    box, names = box_of(tmp_path / 'models' / 'isle.glb')
    assert asked == ['fields/area014'] and names == ['m_P_D_014_House_01']
    assert abs(box[0] - 2.0) < 1e-4 and abs(box[1] - 6.0) < 1e-4      # one square left of the door cell, three right of it
    # Let's Go's house leaves the list; its door's swinging leaf stays, in the front's own doorway (the facade at the door cell's near edge)
    left = json.loads((tmp_path / 'models' / 'isle.json').read_text())['pieces']
    assert [(p['model'], p['door'], p['at']) for p in left] == [('pieces/leaf.glb', 'isle:door:0', [3.88, 0.0, 3.0])]
    assert not sinnoh_dress.make(str(tmp_path), 'isle_house', scene, said.append)      # the inside is Let's Go's room


def test_the_dress_takes_the_place_of_let_s_go_s_tiles_in_the_zone_s_own_files(tmp_path):
    """The game reads models/<zone>.glb and models/<zone>.json as it does already; Let's Go's list is kept beside them."""
    (tmp_path / 'models').mkdir()
    rows = [dict(model='pieces/floor.glb', at=[1.5, 0.0, 1.5], turn=0, scale=[1, 1, 1], dress='floor'),
            dict(model='pieces/boulder.glb', at=[2.5, 0.0, 1.5], turn=0, scale=[1, 1, 1]),
            dict(model='pieces/house.glb', at=[3.5, 0.0, 1.5], turn=0, scale=[1, 1, 1], house='isle:door:0')]
    (tmp_path / 'models' / 'chamber.json').write_text(json.dumps(dict(pieces=rows, tops=[[0, 0, 100]])))
    done, said, _ = made(tmp_path, ['######', '#....#', '#....#', '######'], [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)])
    assert done, said
    worn = json.loads((tmp_path / 'models' / 'chamber.json').read_text())
    assert [p['model'] for p in worn['pieces']] == ['pieces/boulder.glb', 'pieces/house.glb'] and worn['tops'] == [[0, 0, 100]]
    assert json.loads((tmp_path / 'models' / 'chamber.letsgo.json').read_text())['pieces'] == rows
    assert sinnoh_dress.make(str(tmp_path), 'chamber', lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__,
                             lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255))), said.append)
    assert json.loads((tmp_path / 'models' / 'chamber.letsgo.json').read_text())['pieces'] == rows      # a second run keeps Let's Go's list


def test_a_zone_let_s_go_has_a_model_of_is_not_dressed(tmp_path):
    done, said, zone = made(tmp_path, ['######', '#....#', '#....#', '######'], [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)])
    (tmp_path / 'zones' / 'chamber.json').write_text(json.dumps(dict(zone, source=dict(pack='made/up'))))
    assert not sinnoh_dress.make(str(tmp_path), 'chamber', lambda bundle: 1 / 0, said.append)


def test_a_grade_b_room_stands_the_set_s_own_pillar_on_each_cell_shut_inside_it():
    """The dress was the set's floor and wall alone: nothing of the set stood in the room. A shut cell standing free of the outline takes the
    set's own column or thing, shrunk into its cell, in the block's place."""
    cells = ['#######', '#.....#', '#..#..#', '#.....#', '#######']
    pillar = piece('P_D_004_Piller_01', 4, at=(20, 3, 20))
    meshes = dict(MESHES)
    meshes[4] = plate(-1, 1, 1.5, -1, 1)      # two cells wide: shrunk to one
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2), pillar]
    out = sinnoh_dress.tiled(dict(zone='c', cells=cells), pieces, meshes.__getitem__)
    stood_ = [o for o in out if o[0]['name'] == 'm_P_D_004_Piller_01']
    assert len(stood_) == 1
    low, high = sinnoh_dress.box(stood_[0][1])
    assert abs(low[0] - 3.0) < 1e-6 and abs(high[0] - 4.0) < 1e-6 and abs(low[2] - 2.0) < 1e-6 and abs(high[2] - 3.0) < 1e-6 and abs(low[1]) < 1e-6
    assert not [o for o in out if o[0]['name'] == 'm_P_D_004_Wall_01_1F_02']


def test_the_second_dress_lays_the_floor_on_the_first_dresss_ground_and_draws_no_wall():
    """D-1665: a second dress lays floor, ice and props; the walls and their tops stay Let's Go's. A place with levels keeps them."""
    zone = dict(zone='c', kind='cave', cells=['##', '..', '..'], walls=['rr', '  ', '  '], heights=[[100] * 2, [100] * 2, [50] * 2])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    out = {o[0]['name']: o for o in sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__)}
    assert list(out) == ['m_P_D_004_Floor_01_1F_02'] and {p[1] for p in out['m_P_D_004_Floor_01_1F_02'][1]} == {1.0, 0.5}


def test_the_second_dress_draws_nothing_over_a_stair_that_goes_down():
    cells = ['######', '#....#', '##...#', '######']
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    over = lambda zone: {(int(sum(p[0] for p in m[1][i:i + 4]) / 4), int(sum(p[2] for p in m[1][i:i + 4]) / 4))
                         for m in sinnoh_dress.tiled(dict(zone, cells=cells), pieces, MESHES.__getitem__) for i in range(0, len(m[1]), 4)}
    assert (1, 2) not in over(dict(zone='c')) and (1, 1) in over(dict(zone='c'))
    # the Tower's stair down is read from its tiles (its one design), no row names it
    tiles = [[0x281] * 18 for _ in range(12)]
    for x, z in ((2, 6), (3, 6), (2, 7), (3, 7)):
        tiles[z][x] = 0x30D
    x, z = 2, 6
    tower = dict(zone='trainer_tower_1f', cells=['.' * 18] * 12, tiled_rows=made_tiled.of_tiles(tiles, 'trainer_tower')['rows'])
    got = {(int(sum(p[0] for p in m[1][i:i + 4]) / 4), int(sum(p[2] for p in m[1][i:i + 4]) / 4))
           for m in sinnoh_dress.tiled(tower, pieces, MESHES.__getitem__) for i in range(0, len(m[1]), 4)}
    assert (x, z) not in got and (x - 1, z) in got


def test_a_thing_that_stands_outside_the_plan_is_no_step_of_it():
    """Mt. Ember's summit: its rock stands out to 22 cells left of a plan 19 cells wide, and a cell read from the row's other end stopped the whole place."""
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    zone = dict(zone='c', cells=['####', '#..#', '#..#', '####'], floor=['aaaa', 'aaas', 'aaaa', 'aaaa'], floor_kinds=dict(a='rock', s='stairs'))
    laid = lambda things: sorted(tuple(p) for m in sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__, things=things) for p in m[1])
    assert laid({(-22, 1), (1, -9), (30, 1), (1, 30)}) == laid(())
    assert laid({(-1, 1)}) == laid(())      # never the cell at the row's other end


def test_the_dress_keeps_the_first_dresss_walls(tmp_path):
    (tmp_path / 'models').mkdir()
    rows = [dict(model='pieces/floor.glb', at=[1.5, 0.0, 1.5], turn=0, scale=[1, 1, 1], dress='floor'),
            dict(model='pieces/wall.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='wall')]
    (tmp_path / 'models' / 'chamber.json').write_text(json.dumps(dict(pieces=rows)))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 'chamber.json').write_text(json.dumps(dict(zone='chamber', origin=[0, 0], width=6, height=4, cells=['######', '#....#', '#....#', '######'])))
    (tmp_path / 'layers' / 'chamber.json').write_text(json.dumps(dict(dress2=dict(set='ruin_room', grade='B'))))
    said = []
    assert sinnoh_dress.make(str(tmp_path), 'chamber', lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__,
                             lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255))), said.append), said
    assert [p['model'] for p in json.loads((tmp_path / 'models' / 'chamber.json').read_text())['pieces']] == ['pieces/wall.glb']


def test_ice_and_thin_ice_cells_wear_the_one_made_ice(tmp_path):
    """The dress that is seen wore the floor's picture made pale: flat tiles. Both dresses wear the ice made by rule."""
    import made_ice
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='c', kind='cave', width=3, height=1, origin=[0, 0], cells=['...'], floor_kinds={'f': 'ground', 'i': 'ice', 'n': 'thin_ice'}, floor=['fin'])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__)
    cells = lambda name: {int(sum(p[0] for p in m[1][i:i + 4]) // 4) for m in drawn if m[0]['name'] == name for i in range(0, len(m[1]), 4)
                          if len({p[1] for p in m[1][i:i + 4]}) == 1}
    assert cells('m_P_D_004_Floor_01_1F_02') == {0} and cells('ice_made') == {1, 2} and cells('ice_frost') <= {1, 2} and cells('ice_frost')
    model, settings = sinnoh_dress.as_model(drawn, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)), str(tmp_path))
    with Image.open(tmp_path / 'ice_made.png') as sheet:
        assert sheet.convert('RGBA').tobytes() == made_ice.sheet_picture().convert('RGBA').tobytes()
    worn = next(s for s in settings if s['name'] == 'ice_made')
    assert worn['shader'] == 'FieldObjectShader_Emission' and any(m['slot'] == 'EmissionMap' for m in worn['maps'])



def test_a_pillar_on_a_shut_cell_of_a_high_floor_stands_on_that_floor():
    """The free cell is drawn as floor at its height (made_ground): a pillar left at height 0 would be buried under it."""
    cells = ['#######', '#.....#', '#..#..#', '#.....#', '#######']
    meshes = dict(MESHES)
    meshes[4] = plate(-0.4, 0.4, 1.5, -0.4, 0.4)
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2), piece('P_D_004_Piller_01', 4, at=(20, 3, 20))]
    out = sinnoh_dress.tiled(dict(zone='c', cells=cells, heights=[[150] * 7 for _ in cells]), pieces, meshes.__getitem__)
    stood_ = next(o for o in out if o[0]['name'] == 'm_P_D_004_Piller_01')
    assert abs(sinnoh_dress.box(stood_[1])[0][1] - 1.5) < 1e-6


def test_the_floor_is_drawn_under_a_prop_on_a_free_cell():
    """The prop does not fill its cell: with no floor under it the cell was a black square."""
    cells = ['#######', '#.....#', '#..#..#', '#.....#', '#######']
    meshes = dict(MESHES)
    meshes[4] = plate(-0.4, 0.4, 1.5, -0.4, 0.4)
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2), piece('P_D_004_Piller_01', 4, at=(20, 3, 20))]
    out = sinnoh_dress.tiled(dict(zone='c', cells=cells), pieces, meshes.__getitem__)
    floor = next(o for o in out if o[0]['name'] == 'm_P_D_004_Floor_01_1F_02')
    assert any(all(3 <= p[0] <= 4 and 2 <= p[2] <= 3 for p in floor[1][i:i + 4]) for i in range(0, len(floor[1]), 4))


def test_a_prop_that_stands_on_the_ice_stands_on_ice():
    """Its own cell is shut and names no floor: it takes the floor around it, or it sat on a dark square in the sheet."""
    cells = ['#######', '#.....#', '#..#..#', '#.....#', '#######']
    zone = dict(zone='c', cells=cells, floor=['iiiiiii', 'iiiiiii', 'iii.iii', 'iiiiiii', 'iiiiiii'], floor_kinds={'i': 'ice'})
    meshes = dict(MESHES)
    meshes[4] = plate(-0.4, 0.4, 1.5, -0.4, 0.4)
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2), piece('P_D_004_Piller_01', 4, at=(20, 3, 20))]
    ice = next(o for o in sinnoh_dress.tiled(zone, pieces, meshes.__getitem__) if o[0]['name'] == 'ice_made')
    assert any(all(3 <= p[0] <= 4 and 2 <= p[2] <= 3 for p in ice[1][i:i + 4]) for i in range(0, len(ice[1]), 4))


def test_a_wall_picture_that_is_an_atlas_gives_only_its_straight_courses(tmp_path):
    """A set's wall picture laid whole over every top and side showed its corner pieces and their black corner: black wedges over the rooms."""
    atlas = Image.new('RGBA', (64, 64), (90, 80, 70, 255))
    atlas.paste((0, 0, 0, 255), (0, 0, 16, 16))
    atlas.paste((10, 200, 10, 255), (0, 32, 64, 64))      # the straight courses
    plain = Image.new('RGBA', (64, 64), (90, 80, 70, 255))
    for name, picture, height, colour in (('atlas', atlas, 32, (10, 200, 10, 255)), ('plain', plain, 64, (90, 80, 70, 255))):
        drawn = [(dict(name=name, pictures={slot: name for slot in sinnoh_dress.PICTURE}), [(0, 0, 0), (1, 0, 0), (1, 0, 1)], [(0, 1, 0)] * 3,
                  [(0.0, 0.0), (1.0, 0.0), (1.0, 0.5)], [(0, 1, 2)])]
        (tmp_path / name).mkdir()
        model, settings = sinnoh_dress.as_model(drawn, lambda p: picture, str(tmp_path / name))
        with Image.open(tmp_path / name / (name + '.png')) as made:
            assert made.size == (64, height) and made.getpixel((2, 2)) == colour, name
        data = model['meshes'][0]['data']
        assert struct.unpack_from('<8f', data, 64)[7] == (1.0 if name == 'atlas' else 0.5), name      # as large on the wall as before


def test_a_floor_picture_with_see_through_texels_gives_only_its_whole_columns(tmp_path):
    """A set's floor picture is a sheet of several panels, its unused corner see-through: laid whole and drawn solid it put near-black
    sheets on the floor, two cells wide, every ten cells (BUG-5e1a7c07, NAVEL ROCK)."""
    sheet = Image.new('RGBA', (64, 64), (60, 50, 40, 255))      # the darker panel
    sheet.paste((71, 63, 65, 0), (0, 32, 32, 64))      # nothing painted there
    sheet.paste((140, 134, 115, 255), (32, 0, 64, 64))      # the whole columns
    drawn = [(dict(name='floor', ground=True, pictures={slot: 'floor' for slot in sinnoh_dress.PICTURE}), [(0, 0, 0), (1, 0, 0), (1, 0, 1)],
              [(0, 1, 0)] * 3, [(0.0, 0.0), (1.0, 0.0), (1.0, 0.5)], [(0, 1, 2)])]
    model, _ = sinnoh_dress.as_model(drawn, lambda p: sheet, str(tmp_path))
    with Image.open(tmp_path / 'floor.png') as made:
        assert made.size == (32, 64) and made.convert('RGBA').getextrema()[3] == (255, 255) and made.getpixel((1, 40))[:3] == (140, 134, 115)
    assert struct.unpack_from('<8f', model['meshes'][0]['data'], 32)[6] == 2.0      # as large on the floor as before


def test_icefall_s_floor_is_a_pale_ice_and_its_thin_ice_a_bluer_sheet(tmp_path):
    """FireRed draws Icefall's plain floor icy, though only its thin cells behave as ice: the set's dark floor left the cave with no ice at all.
    His floor is the paler icy one and his snow lies on the high ground (BUG-5e1a7c4b)."""
    import made_ice
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='icefall_cave_1f', kind='cave', width=3, height=1, origin=[0, 0], cells=['...'], floor_kinds={'c': 'cave', 'n': 'thin_ice'}, floor=['ccn'])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__)
    names = [m[0]['name'] for m in drawn]
    assert 'ice_floor' in names and 'ice_snow' not in names and 'm_P_D_004_Floor_01_1F_02' not in names and 'ice_made' in names
    sinnoh_dress.as_model(drawn, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)), str(tmp_path))
    mean = lambda name: Image.open(tmp_path / name).convert('RGB').resize((1, 1)).getpixel((0, 0))
    floor, sheet = mean('ice_floor.png'), mean('ice_made.png')
    assert min(floor) > 160 and floor[2] >= floor[0]      # pale, never yellow
    assert sum(abs(a - b) for a, b in zip(floor, sheet)) >= 30, 'the thin sheet is told from the floor'


def test_a_place_the_set_cannot_dress_is_a_stopped_map(tmp_path, monkeypatch):
    """A set with no floor picture left the place undressed and the step ended as if whole: it is a stopped map by name."""
    import import_letsgo_world
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 'chamber.json').write_text(json.dumps(dict(zone='chamber', origin=[0, 0], width=4, height=3, cells=['####', '#..#', '####'])))
    (tmp_path / 'layers' / 'chamber.json').write_text(json.dumps(dict(dress2=dict(set='ruin_room', grade='A'))))
    monkeypatch.setattr(sinnoh_dress, 'read_bundle', lambda open_bundle: lambda bundle: ([piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__, lambda p: None))
    said = []
    assert not import_letsgo_world.dresser(None, str(tmp_path), said.append)('chamber')
    assert any(line.startswith('STOPPED MAP chamber: step world dress: ValueError') for line in said), said


def test_a_pale_cell_is_a_ground_apart_the_set_draws_no_floor_over(tmp_path):
    """BUG-5e1a7c22, design cave-floor-kinds G3: the set holds one floor, so the platform, the gems' rings and Ruby Path's pale ground were
    its brown. A pale ground is one apart: the first dress's own piece of it stays in the list, and the set draws nothing of its own there."""
    zone = dict(zone='dotted_hole_b1f', kind='cave', width=13, height=11, origin=[0, 0], cells=['#############'] + ['#...........#'] * 9 + ['#############'],
                floor_kinds={'c': 'cave', 'o': 'pit', 'e': 'pale'},
                floor=['             ', ' cccccoccccc ', ' ccccccccccc ', ' ccccccccc c ', ' cccceeecccc ', ' occce eccco ', ' cccceeecccc ', ' ccc ccccccc ',
                       ' ccccccccccc ', ' cccccoccccc ', '             '])
    drawn = sinnoh_dress.tiled(zone, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__)
    pale = {(x, z) for z, row in enumerate(zone['floor']) for x, c in enumerate(row) if c == 'e'}
    laid = {tuple(int(sum(p[i] for p in m[1][k:k + 4]) // 4) for i in (0, 2)) for m in drawn for k in range(0, len(m[1]), 4)
            if len({p[1] for p in m[1][k:k + 4]}) == 1}
    assert pale <= sinnoh_dress.apart_cells(zone) and not laid & pale
    assert [m[0]['name'] for m in drawn if 'pale' in m[0]['name']] == []


def dressed_cave(tmp_path, tileset, layer_set):
    cells = ['#####', '#...#', '#####']
    (tmp_path / 'zones').mkdir(exist_ok=True)
    (tmp_path / 'layers').mkdir(exist_ok=True)
    zone = dict(zone='chamber', kind='cave', tileset=tileset, origin=[0, 0], width=5, height=3, cells=cells)
    (tmp_path / 'zones' / 'chamber.json').write_text(json.dumps(zone))
    (tmp_path / 'layers' / 'chamber.json').write_text(json.dumps(dict(dress2=dict(set=layer_set, grade='B'))))
    said = []
    scene = lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)))
    return sinnoh_dress.make(str(tmp_path), 'chamber', scene, said.append), said


def test_an_earth_set_lays_no_floor_in_a_stone_cave(tmp_path):
    """Design G3: every earth set's floor is brown earth; in a pale or blue cave FireRed draws none, so Let's Go's floor stays there whole, and
    a list an older Setup dressed is put back from its kept copy."""
    for n, (tileset, layer_set) in enumerate((('seafoam_islands', 'ruin_hall'), ('navel_rock', 'spear_pillar'), ('seafoam_islands', 'turnback'), ('navel_rock', 'stark'))):
        folder = tmp_path / str(n)
        (folder / 'models').mkdir(parents=True)
        kept = dict(pieces=[dict(model='pieces/floor.glb', at=[1.5, 0.0, 1.5], turn=0, scale=[1, 1, 1], dress='floor')])
        (folder / 'models' / 'chamber.letsgo.json').write_text(json.dumps(kept))
        (folder / 'models' / 'chamber.json').write_text(json.dumps(dict(pieces=[])))
        (folder / 'models' / 'chamber.glb').write_bytes(b'the set')
        done, said = dressed_cave(folder, tileset, layer_set)
        assert not done and len(said) == 1, (layer_set, said)
        assert json.loads((folder / 'models' / 'chamber.json').read_text()) == kept and not (folder / 'models' / 'chamber.glb').exists(), layer_set
    # an earth set in an earth cave, and a set of flagstones in a pale one, dress as before
    for n, (tileset, layer_set) in enumerate((('cave', 'ruin_hall'), ('navel_rock', 'legend_room'))):
        (tmp_path / ('b%d' % n)).mkdir()
        done, said = dressed_cave(tmp_path / ('b%d' % n), tileset, layer_set)
        assert done, said


def ground_piece(path, pictures):
    """A glb of one cell's two triangles wearing Let's Go's ground material: {slot: picture name}, 2 pictures a cell."""
    positions = [(1.0, 0.0, 1.0), (1.0, 0.0, 2.0), (2.0, 0.0, 2.0), (2.0, 0.0, 1.0)]
    uvs = [(2 * x, 2 * z) for x, _, z in positions]
    binary = struct.pack('<12f', *[c for p in positions for c in p]) + struct.pack('<8f', *[c for t in uvs for c in t]) + struct.pack('<6H', 0, 1, 2, 0, 2, 3)
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=48), dict(buffer=0, byteOffset=48, byteLength=32), dict(buffer=0, byteOffset=80, byteLength=12)],
             accessors=[dict(bufferView=0, componentType=5126, type='VEC3', count=4), dict(bufferView=1, componentType=5126, type='VEC2', count=4),
                        dict(bufferView=2, componentType=5123, type='SCALAR', count=6)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, TEXCOORD_0=1), indices=2, material=0)])],
             images=[dict(uri='../pictures/%s.ktx2' % n, mimeType='image/ktx2', name=n) for n in pictures.values()], samplers=[dict(wrapS=10497, wrapT=10497)],
             textures=[dict(sampler=0, source=i) for i in range(len(pictures))],
             materials=[dict(name='ground', extras=dict(lg=dict(shader='FieldGroundShader01'), lg_world=dict(maps=[dict(slot=s, name=n, texture=i) for i, (s, n) in enumerate(pictures.items())])))])
    head = json.dumps(j).encode()
    head += b' ' * (-len(head) % 4)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b'glTF' + struct.pack('<II', 2, 28 + len(head) + len(binary)) + struct.pack('<I4s', len(head), b'JSON') + head + struct.pack('<I4s', len(binary), b'BIN\0') + binary)


def test_an_apart_ground_s_first_ground_is_the_floor_round_it_in_both_dresses(tmp_path, monkeypatch):
    """Design G3: the second ground is the same in both dresses; where the set lays its floor the apart piece's FIRST ground is the set's floor
    picture, so its band ends in the floor that lies round it."""
    import numpy
    import unseen
    slots = dict(GroundTex01='sand1', GroundTex02='sand2', GrassTex01='stone1', GrassTex02='stone2', BlendTex='blend')
    ground_piece(tmp_path / 'pieces' / 'sand.glb', slots)
    rows = [dict(model='pieces/sand.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')]
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'room.json').write_text(json.dumps(dict(pieces=rows)), encoding='utf-8')
    monkeypatch.setattr(unseen, 'parts', lambda path: [('m', numpy.array([[[1.0, 0.0, 1.0], [1.0, 0.0, 2.0], [2.0, 0.0, 2.0]]]))])
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    zone = dict(zone='room', kind='cave', width=3, height=3, origin=[0, 0], cells=['...'] * 3, floor_kinds={'c': 'cave', 's': 'sand'}, floor=['ccc', 'csc', 'ccc'])
    out = sinnoh_dress.apart_floor(str(tmp_path), 'room', zone, [piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__,
                                   lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)))
    assert list(out) == [json.dumps(rows[0], sort_keys=True)]
    again = out[json.dumps(rows[0], sort_keys=True)]
    assert again['model'] != rows[0]['model']
    data = (tmp_path / again['model']).read_bytes()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    wears = {m['slot']: j['images'][j['textures'][m['texture']]['source']] for m in j['materials'][0]['extras']['lg_world']['maps']}
    assert [wears[s]['name'] for s in ('GroundTex01', 'GroundTex02', 'BlendTex')] == ['sand1', 'sand2', 'blend']
    assert wears['GrassTex01']['name'] == wears['GrassTex02']['name'] == 'set_floor'
    assert (tmp_path / wears['GrassTex01']['uri'][3:]).is_file()
    assert data[-92:] == (tmp_path / 'pieces' / 'sand.glb').read_bytes()[-92:]      # the piece's own faces and places, as they were


def test_a_dressed_place_draws_as_many_grounds_as_its_zone_names(tmp_path, monkeypatch):
    """D-2137: Lost Cave's rooms 11 to 14 name a sand patch in a cave floor; the set holds one floor and drew it all as that."""
    import numpy
    import unseen
    cells = ['.....'] * 3
    zone = dict(zone='lost_cave_room11', kind='cave', width=5, height=3, origin=[0, 0], cells=cells, floor_kinds={'c': 'cave', 's': 'sand'},
                floor=['ccccc', 'cssscc'[:5], 'ccccc'])
    drawn = sinnoh_dress.tiled(zone, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__)
    laid = {tuple(int(sum(p[i] for p in m[1][k:k + 4]) // 4) for i in (0, 2)) for m in drawn for k in range(0, len(m[1]), 4)
            if len({p[1] for p in m[1][k:k + 4]}) == 1}
    sand = {(1, 1), (2, 1), (3, 1)}
    assert not laid & sand and (0, 0) in laid
    # and Let's Go's own sand piece stays in the list where the floor's piece goes
    flat = lambda xs: numpy.array([[[x, 0.0, 1.0], [x + 1, 0.0, 1.0], [x + 1, 0.0, 2.0]] for x in xs])
    monkeypatch.setattr(unseen, 'parts', lambda path: [('m', flat((1, 2, 3)) if 'sand' in path else flat((0, 1)))])
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    rows = [dict(model='pieces/%s.glb' % n, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor') for n in ('cave', 'sand')]
    listed = tmp_path / 'models' / 'room.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=rows)), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'room', shell=False, keep=sinnoh_dress.apart_cells(zone))
    assert json.loads(listed.read_text(encoding='utf-8'))['pieces'] == rows[1:]


def test_the_second_dress_keeps_a_rock_s_snow_and_the_lumps(tmp_path):
    """BUG-5e1a7c4b: a fence (it holds today): both dresses stand the same rocks, snow and lumps."""
    stands = [dict(model='pieces/%s.glb' % n, at=[0.5, 0, 0.5], turn=0, scale=[1, 1, 1]) for n in ('rock', 'snow', 'lump')]
    rows = [dict(stands[0], model='pieces/floor.glb', dress='floor'), dict(stands[0], model='pieces/wall.glb', dress='wall'), *stands]
    listed = tmp_path / 'models' / 'icefall_cave_1f.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=rows)), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'icefall_cave_1f')
    assert json.loads(listed.read_text(encoding='utf-8'))['pieces'][-3:] == stands
    assert json.loads((tmp_path / 'models' / 'icefall_cave_1f.letsgo.json').read_text(encoding='utf-8'))['pieces'] == rows


def test_the_second_dress_keeps_icefall_s_growth_and_its_edge(tmp_path):
    """BUG-5e1a7c4b: under the second dress too the growth is its own pale green, not the set's floor nor the plain ice."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    zone = dict(zone='icefall_cave_1f', kind='cave', width=3, height=1, origin=[0, 0], cells=['...'], floor_kinds={'c': 'cave', 'm': 'growth'}, floor=['cmc'])
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    drawn = sinnoh_dress.tiled(zone, pieces, MESHES.__getitem__)
    names = [m[0]['name'] for m in drawn]
    assert {'ice_floor', 'ice_growth', 'ice_growth_edge'} <= set(names), names
    sinnoh_dress.as_model(drawn, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)), str(tmp_path))
    r, g, b = Image.open(tmp_path / 'ice_growth.png').convert('RGB').resize((1, 1)).getpixel((0, 0))
    assert g > r and g > b


def test_a_sand_floor_that_is_the_whole_place_is_floored_like_any_floor():
    """BUG-5e1a7c5b, Mt. Ember's summit: all but one walked cell is sand. Taken for a ground apart, the set drew no floor there, and no
    joined piece of Let's Go's floor lay on sand alone, so 89 walked cells had nothing under them."""
    cells = ['.....'] * 3
    zone = dict(zone='mt_ember_summit', kind='cave', width=5, height=3, origin=[0, 0], cells=cells, floor_kinds={'c': 'cave', 's': 'sand'},
                floor=['sssss', 'sscss', 'sssss'])
    drawn = sinnoh_dress.tiled(zone, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__)
    laid = {tuple(int(sum(p[i] for p in m[1][k:k + 4]) // 4) for i in (0, 2)) for m in drawn for k in range(0, len(m[1]), 4)
            if len({p[1] for p in m[1][k:k + 4]}) == 1}
    assert laid >= {(x, z) for z in range(3) for x in range(5)}, 'every walked cell has a floor'
    assert sinnoh_dress.apart_cells(zone) == set(), 'and no piece of the first dress is owed for it'


def test_a_sand_floor_of_let_s_go_s_own_piece_stays_though_most_of_the_place_is_sand(tmp_path, monkeypatch):
    """BUG-5e1a7c34, Tanoby Key: 39 of 52 cells are sand and Let's Go's own sand piece lies on all of them, yet the set's brown floor was
    laid over the whole. A piece shared with other floor (Mt. Ember's summit) is not sand's own: the set floors there as before."""
    import numpy
    import unseen
    zone = dict(zone='tanoby_key', kind='cave', width=4, height=2, origin=[0, 0], cells=['....'] * 2, floor_kinds={'c': 'cave', 's': 'sand'},
                floor=['ssss', 'sscc'])
    sand = [(x, z) for z, row in enumerate(zone['floor']) for x, c in enumerate(row) if c == 's']
    (tmp_path / 'models').mkdir()
    for mixed in (False, True):
        under = sand + ([(2, 1), (3, 1)] if mixed else [])
        faces = numpy.array([[[x + 0.2, 0.0, z + 0.2], [x + 0.2, 0.0, z + 0.8], [x + 0.8, 0.0, z + 0.8]] for x, z in under])
        (tmp_path / 'models' / 'tanoby_key.json').write_text(json.dumps(dict(pieces=[dict(model='pieces/s.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')])), encoding='utf-8')
        monkeypatch.setattr(unseen, 'parts', lambda path: [('m', faces)])
        monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
        got = sinnoh_dress.own_ground(str(tmp_path), 'tanoby_key', zone)
        assert got == (() if mixed else ('sand',))
        assert sinnoh_dress.apart_cells(dict(zone, own_ground=got)) == (set() if mixed else set(sand))


def flat_piece(path, cells):
    """A made piece file with one face in each of `cells`, at [0, 0, 0] as the maker's one-piece floors stand."""
    import numpy
    points = numpy.array([p for x, z in cells for p in ((x, 0.0, z), (x + 1, 0.0, z), (x + 1, 0.0, z + 1))], numpy.float32)
    order = numpy.arange(len(points), dtype=numpy.uint32)
    binary = points.tobytes() + order.tobytes()
    head = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))],
                bufferViews=[dict(buffer=0, byteOffset=0, byteLength=points.nbytes), dict(buffer=0, byteOffset=points.nbytes, byteLength=order.nbytes)],
                accessors=[dict(bufferView=0, componentType=5126, count=len(points), type='VEC3', min=points.min(0).tolist(), max=points.max(0).tolist()),
                           dict(bufferView=1, componentType=5125, count=len(order), type='SCALAR')],
                materials=[dict(name='sand')], meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])],
                nodes=[dict(mesh=0)], scenes=[dict(nodes=[0])], scene=0)
    text = json.dumps(head).encode()
    text += b' ' * (-len(text) % 4)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(binary)) + struct.pack('<II', len(text), 0x4E4F534A) + text
                     + struct.pack('<II', len(binary), 0x004E4942) + binary)


def drawn_cells(world, row):
    import math
    import unseen
    return {(math.floor(sum(p[0] for p in t) / 3), math.floor(sum(p[2] for p in t) / 3))
            for _, part in unseen.parts(os.path.join(world, row['model'])) if len(part) for t in unseen.stood(part, row)}


def test_a_sand_piece_that_runs_under_the_rock_keeps_its_faces_on_the_sand(tmp_path):
    """BUG-5e1a7c39: Mt. Ember's one sand piece also lies under shut tops and steps, so the second dress took it whole and the way was brown."""
    # (sand the smaller part of the named floor, as on Mt. Ember's slope: a sand that is most of it is not apart, BUG-5e1a7c5b)
    zone = dict(floor_kinds={'c': 'cave', 's': 'sand'}, floor=['csss cccc'])
    flat_piece(tmp_path / 'pieces' / 'sand.glb', [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)])
    listed = tmp_path / 'models' / 'mt.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[dict(model='pieces/sand.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')])), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'mt', shell=False, keep=sinnoh_dress.apart_cells(zone))
    kept, = json.loads(listed.read_text(encoding='utf-8'))['pieces']
    assert drawn_cells(str(tmp_path), kept) == {(1, 0), (2, 0), (3, 0)}


def test_the_set_s_floor_is_not_laid_over_the_sand_out_of_doors(tmp_path, monkeypatch):
    """BUG-5e1a7c39: out of doors the set's floor takes the first floor's own faces, the sand's among them, and covered the kept piece."""
    face = lambda x: [(x, 0.0, 0.0), (x + 1, 0.0, 0.0), (x + 1, 0.0, 1.0)]
    monkeypatch.setattr(sinnoh_dress, 'first_floor', lambda world, name: [face(0), face(1), face(2)])
    zone = dict(kind='route', floor_kinds={'c': 'cave', 's': 'sand'}, floor=['csc'])
    assert sinnoh_dress.outdoor_floor(str(tmp_path), 'mt', zone) == [face(0), face(2)]


def laid_cells(drawn):
    return [tuple(int(sum(p[i] for p in m[1][k:k + 4]) // 4) for i in (0, 2)) for m in drawn for k in range(0, len(m[1]), 4)
            if len({p[1] for p in m[1][k:k + 4]}) == 1]


def test_a_pale_main_floor_is_laid_in_the_second_dress_as_in_the_first(tmp_path):
    """BUG-5e1a7c22: the pale that is most of Ruby Path B4F was the set's brown."""
    zone = dict(zone='z', kind='cave', width=5, height=5, origin=[0, 0], cells=['.....'] * 5, floor_kinds={'e': 'pale', 'c': 'cave'},
                floor=['eeeee', 'eeeee', 'eccce', 'eeeee', 'eeeee'])
    pale = {(x, z) for z, row in enumerate(zone['floor']) for x, c in enumerate(row) if c == 'e'}
    plain = {(x, z) for x in range(5) for z in range(5)} - pale
    assert sinnoh_dress.apart_cells(zone) == pale
    drawn = sinnoh_dress.tiled(zone, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__)
    laid = set(laid_cells(drawn))
    assert not laid & pale and plain <= laid
    flat_piece(tmp_path / 'pieces' / 'pale.glb', sorted(pale))
    flat_piece(tmp_path / 'pieces' / 'plain.glb', sorted(plain))
    rows = [dict(model='pieces/%s.glb' % n, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor') for n in ('plain', 'pale')]
    listed = tmp_path / 'models' / 'z.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=rows)), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'z', shell=False, keep=sinnoh_dress.apart_cells(zone))
    kept, = json.loads(listed.read_text(encoding='utf-8'))['pieces']
    assert kept['model'] == 'pieces/pale.glb' and drawn_cells(str(tmp_path), kept) == pale


def test_a_thing_s_cell_inside_a_ground_apart_has_one_floor_under_it(tmp_path):
    """BUG-5e1a7c22: a shut plate's cell in a pale ring had no floor after the second dress."""
    zone = dict(zone='z', kind='cave', width=5, height=5, origin=[0, 0], cells=['.....', '.....', '..#..', '.....', '.....'],
                floor_kinds={'e': 'pale', 'c': 'cave'}, floor=['ccccc', 'ceeec', 'ce ec', 'ceeec', 'ccccc'])
    things = {(2, 2)}
    cells = sinnoh_dress.apart_cells(zone, things, things)
    ring = {(x, z) for x in (1, 2, 3) for z in (1, 2, 3)}
    assert cells == ring
    drawn = sinnoh_dress.tiled(zone, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)], MESHES.__getitem__, floored=things, things=things, apart=cells)
    set_floor = laid_cells(drawn)
    flat_piece(tmp_path / 'pieces' / 'pale.glb', sorted(ring))
    kept = drawn_cells(str(tmp_path), sinnoh_dress.kept_part(str(tmp_path), dict(model='pieces/pale.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor'), cells))
    assert (2, 2) in kept and not set(set_floor) & kept
    assert kept | set(set_floor) == {(x, z) for x in range(5) for z in range(5)}


def test_the_gem_room_s_ring_is_kept_as_it_stands():
    """BUG-5e1a7c22, a fence (it holds what is right): Ruby Path B5F's ring stays the pale ground apart and the ladder's cell is not in it."""
    floor = ['            ', ' cccccccccc ', ' cccccccccc ', ' cccccccccc ', ' cceeeeeecc ', ' cceccccecc ', ' cceccccecc ', ' cceccccecc ',
             ' cceccccecc ', ' cceccccecc ', ' cceeeeeecc ', ' cccccccccc ', ' cccccclccc ', ' cccccccccc ', '            ']
    cells = ['############'] + ['#..........#'] * 13 + ['############']
    zone = dict(zone='z', kind='cave', width=12, height=15, origin=[0, 0], cells=cells, floor_kinds={'c': 'cave', 'e': 'pale', 'l': 'ladder'}, floor=floor)
    pale = {(x, z) for z, row in enumerate(floor) for x, c in enumerate(row) if c == 'e'}
    assert sinnoh_dress.apart_cells(zone) == pale and len(pale) == 22


def test_a_cave_s_walls_under_fire_red_s_ratio_of_its_second_floor_are_lifted(tmp_path):
    """BUG-5e1a7c6d: Tanoby Key's walls stood at 0.65 of the second dress's floor; FireRed's are 0.96 of its own."""
    import numpy
    (tmp_path / 'pieces').mkdir()
    (tmp_path / 'models').mkdir()

    def wall(name, grey):
        (tmp_path / 'pictures').mkdir(exist_ok=True)
        folder = tmp_path / name
        folder.mkdir()
        Image.new('RGBA', (8, 8), (grey, grey, grey, 255)).save(folder / 'w.png')
        uri = sinnoh_dress.make_zone.Pictures(str(tmp_path), str(folder)).uri('w', {})
        j = dict(textures=[dict(source=0, sampler=0)], samplers=[{}], images=[dict(uri='../' + uri, mimeType='image/ktx2')],
                 materials=[dict(extras=dict(lg_world=dict(maps=[dict(slot='CliffTex01', texture=0)])))])
        head = json.dumps(j).encode()
        head += b' ' * (-len(head) % 4)
        (tmp_path / 'pieces' / (name + '.glb')).write_bytes(struct.pack('<4sII', b'glTF', 2, 20 + len(head)) + struct.pack('<I4s', len(head), b'JSON') + head)
        return dict(model='pieces/%s.glb' % name, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='wall')
    dark, light = wall('dark', 80), wall('light', 130)
    (tmp_path / 'models' / 'room.json').write_text(json.dumps(dict(pieces=[dark, light])), encoding='utf-8')
    zone = dict(zone='room', kind='cave', tileset='digletts_cave', width=3, height=3)
    floor = lambda p: Image.new('RGBA', (8, 8), (130, 130, 130, 255))
    out = sinnoh_dress.lit_walls(str(tmp_path), 'room', zone, [piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, floor)
    assert list(out) == [json.dumps(dark, sort_keys=True)], 'the wall already near the floor is left'
    data = (tmp_path / out[json.dumps(dark, sort_keys=True)]['model']).read_bytes()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    with open(tmp_path / 'pieces' / j['images'][j['textures'][0]['source']]['uri'], 'rb') as f:
        got = float(sinnoh_dress.mips.rgba(f.read())[..., 0].mean())
    assert abs(got / 130 - 0.963) < 0.05, got
    assert sinnoh_dress.lit_walls(str(tmp_path), 'room', dict(zone, tileset='none'), [], None, None) == {}


def test_a_pale_cave_keeps_the_first_dress_s_floor_and_band(tmp_path):
    """BUG-5e1a7c22 asked for FireRed's darker band, not the set's brown earth; BUG-5e1a7c4c: the set's own flat sheet of it showed as a hard
    bar, so a pale cave keeps Let's Go's floor under both dresses, and a list an older Setup dressed is put back."""
    zone = dict(zone='chamber', kind='cave', tileset='cave', width=5, height=3, origin=[0, 0], cells=['.....'] * 3, floor=['eeeee', 'eccce', 'eeeee'],
                floor_kinds={'e': 'pale', 'c': 'cave'})
    kept = dict(pieces=[dict(model='pieces/floor.glb', at=[1.5, 0.0, 1.5], turn=0, scale=[1, 1, 1], dress='floor')])
    for folder in ('models', 'zones', 'layers'):
        (tmp_path / folder).mkdir()
    (tmp_path / 'models' / 'chamber.letsgo.json').write_text(json.dumps(kept))
    (tmp_path / 'models' / 'chamber.json').write_text(json.dumps(dict(pieces=[])))
    (tmp_path / 'models' / 'chamber.glb').write_bytes(b'the set')
    (tmp_path / 'zones' / 'chamber.json').write_text(json.dumps(zone))
    (tmp_path / 'layers' / 'chamber.json').write_text(json.dumps(dict(dress2=dict(set='ruin_hall', grade='B'))))
    said = []
    assert not sinnoh_dress.make(str(tmp_path), 'chamber', lambda bundle: 1 / 0, said.append) and len(said) == 1, said
    assert json.loads((tmp_path / 'models' / 'chamber.json').read_text()) == kept and not (tmp_path / 'models' / 'chamber.glb').exists()


def lg_wall(tmp_path, name, grey):
    """A first-dress wall row of Let's Go's own material: a glb naming one flat picture of `grey` as its CliffTex01."""
    (tmp_path / 'pictures').mkdir(exist_ok=True)
    (tmp_path / 'pieces').mkdir(exist_ok=True)
    folder = tmp_path / name
    folder.mkdir()
    Image.new('RGBA', (8, 8), (grey, grey, grey, 255)).save(folder / 'w.png')
    uri = sinnoh_dress.make_zone.Pictures(str(tmp_path), str(folder)).uri('w', {})
    head = json.dumps(dict(textures=[dict(source=0, sampler=0)], samplers=[{}], images=[dict(uri='../' + uri, mimeType='image/ktx2')],
                           materials=[dict(extras=dict(lg_world=dict(maps=[dict(slot='CliffTex01', texture=0)])))])).encode()
    head += b' ' * (-len(head) % 4)
    (tmp_path / 'pieces' / (name + '.glb')).write_bytes(struct.pack('<4sII', b'glTF', 2, 20 + len(head)) + struct.pack('<I4s', len(head), b'JSON') + head)
    return dict(model='pieces/%s.glb' % name, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='wall')


def snowed_cave(tmp_path):
    zone = dict(zone='icefall_cave_1f', kind='cave', tileset='seafoam_islands', width=3, height=3, origin=[0, 0], cells=['###', '...', '###'],
                floor_kinds={'c': 'cave'}, floor=['   ', 'ccc', '   '])
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'icefall_cave_1f.json').write_text(json.dumps(dict(pieces=[lg_wall(tmp_path, 'dark', 40)])), encoding='utf-8')
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'zones' / 'icefall_cave_1f.json').write_text(json.dumps(zone), encoding='utf-8')
    (tmp_path / 'layers' / 'icefall_cave_1f.json').write_text(json.dumps(dict(dress2=dict(set='ruin_room', grade='B'))), encoding='utf-8')
    return zone


def test_a_snowed_cave_s_second_dress_is_made_to_its_end_with_a_wall_in_its_first(tmp_path):
    """BUG-5e1a7c6f: Icefall's four places stopped (KeyError: 'pictures') on their walls' light against the made ice floor."""
    snowed_cave(tmp_path)
    pieces = [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)]
    said = []
    assert sinnoh_dress.make(str(tmp_path), 'icefall_cave_1f', lambda bundle: (pieces, MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255))), said.append), said
    listed = json.loads((tmp_path / 'models' / 'icefall_cave_1f.json').read_text(encoding='utf-8'))['pieces']
    wall, = [p for p in listed if p.get('dress') == 'wall']
    assert wall['model'] != 'pieces/dark.glb', 'lifted against the made ice, darker than FireRed draws it'


@pytest.mark.parametrize('zone, pieces', [
    ('z', [('P_D_004_Floor_01_1F_02', 1)]),                  # the set's own floor picture
    ('icefall_cave_1f', [('P_D_004_Floor_01_1F_02', 1)]),    # the made ice, over the set's
    ('icefall_cave_1f', []),                                 # the made ice, no floor of the set at all
    ('z', []),                                               # no floor picture: the walls stay
])
def test_the_walls_light_asks_no_floor_for_what_it_lacks(tmp_path, zone, pieces):
    """BUG-5e1a7c6f: every floor floor_of() can give goes through the walls' light; a floor with no picture leaves the walls, never a stop."""
    made = snowed_cave(tmp_path)
    out = sinnoh_dress.lit_walls(str(tmp_path), 'icefall_cave_1f', dict(made, zone=zone), [piece(*p) for p in pieces], MESHES.__getitem__,
                                 lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)))
    assert bool(out) == bool(pieces or zone == 'icefall_cave_1f')


def test_a_stop_in_the_second_dress_leaves_the_place_in_its_first_whole(tmp_path, monkeypatch):
    """BUG-5e1a7c6f: the set's floor and walls were written over the place's model before the call that stopped, its list still the first
    dress's: the place was left half in each."""
    snowed_cave(tmp_path)

    def stop(*a):
        raise KeyError('pictures')
    monkeypatch.setattr(sinnoh_dress, 'lit_walls', stop)
    (tmp_path / 'models' / 'icefall_cave_1f.glb').write_bytes(b'first')
    with pytest.raises(KeyError):
        sinnoh_dress.make(str(tmp_path), 'icefall_cave_1f', lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)],
                          MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255))), [].append)
    assert (tmp_path / 'models' / 'icefall_cave_1f.glb').read_bytes() == b'first'


def test_a_sand_floored_cave_s_second_dress_walls_are_measured_against_its_sand(tmp_path):
    """BUG-5e1a7c6d: they were measured against the set's floor, which lies only round the sand a player sees."""
    from test_make_zone import sand_glb
    zone = dict(zone='tanoby_key', kind='cave', tileset='digletts_cave', floor=['sss', 'ssc'], floor_kinds={'s': 'sand', 'c': 'cave'})
    (tmp_path / 'models').mkdir()
    wall = sand_glb(tmp_path, 'wall', 'CliffTex01', 'cliff001', 90, 'wall')
    sand = sand_glb(tmp_path, 'sand', 'GroundTex01', 'sand01_com', 220, sinnoh_dress.make_zone.FLOOR)
    (tmp_path / 'models' / 'tanoby_key.json').write_text(json.dumps(dict(pieces=[wall, sand])), encoding='utf-8')
    set_floor = lambda p: Image.new('RGBA', (8, 8), (100, 100, 100, 255))      # 90 stood at 0.9 of it: left
    out = sinnoh_dress.lit_walls(str(tmp_path), 'tanoby_key', zone, [piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, set_floor)
    assert list(out) == [json.dumps(wall, sort_keys=True)]


def test_an_added_cave_s_second_dress_walls_take_fire_red_s_colours_over_the_set_s_floor(tmp_path):
    """BUG-5e1a7c4c: one number turns no hue, and under the second dress the floor is the set's. LINEAR LIGHT, colour by colour."""
    from test_make_zone import sand_glb
    (tmp_path / 'models').mkdir()
    wall = sand_glb(tmp_path, 'wall', 'CliffTex01', 'cliff001', 150, 'wall')
    (tmp_path / 'models' / 'altering_cave.json').write_text(json.dumps(dict(pieces=[wall])), encoding='utf-8')
    zone = dict(zone='altering_cave', kind='cave', tileset='rock_tunnel')
    out = sinnoh_dress.lit_walls(str(tmp_path), 'altering_cave', zone, [piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__,
                                 lambda p: Image.new('RGBA', (8, 8), (130, 110, 80, 255)))
    row = out[json.dumps(wall, sort_keys=True)]
    data = (tmp_path / row['model']).read_bytes()
    j = json.loads(data[20:][:struct.unpack_from('<I', data, 12)[0]])
    with open(tmp_path / 'pieces' / j['images'][j['textures'][0]['source']]['uri'], 'rb') as f:
        pixels = sinnoh_dress.make_zone.mips.rgba(f.read())
    with open(sinnoh_dress.make_zone.DRESS, encoding='utf-8') as f:
        want = json.load(f)['cave_colours']['altering_cave']['face']
    # the floor gives its light alone, the wall keeps FireRed's own hue (a brown floor tinted the walls colour by colour, BUG-5e1a7c4c)
    light = sum(w * float(sinnoh_dress.make_zone.in_light(v)) for w, v in zip((0.2126, 0.7152, 0.0722), (130, 110, 80)))
    got = [float(sinnoh_dress.make_zone.in_light(pixels[..., c]).mean()) / light for c in range(3)]
    assert got == pytest.approx(want, abs=0.1), got
