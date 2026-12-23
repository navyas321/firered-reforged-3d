"""The second dress of one kind of place, on a made-up Brilliant Diamond room: no game files."""
import json
import os
import sys

from PIL import Image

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
    box, names = box_of(tmp_path / 'models' / 'chamber.sinnoh.glb')
    assert sorted(names) == ['m_P_D_004_Floor_01_1F_02', 'm_P_D_004_Wall_01_1F_02']      # no stair built for short people, no rock in the way
    assert abs(box[0] - -1.0) < 1e-4 and abs(box[1] - 7.0) < 1e-4                        # the room's middle on the walked cells' middle
    assert any('Rock' in line for line in said)
    assert json.loads((tmp_path / 'zones' / 'chamber.json').read_text()) == zone and not (tmp_path / 'models' / 'chamber.glb').exists()


def test_a_room_smaller_than_the_plan_gives_its_floor_and_wall_to_the_plan_s_own_shape(tmp_path):
    """Grade B (plan-bdsp section 2): FireRed's chambers are 21 x 14 walked cells, the Sinnoh room has 11 open squares."""
    cells = ['#' * 12] + ['#' + '.' * 10 + '#'] * 2 + ['#' * 12]
    done, said, _ = made(tmp_path, cells, [piece('P_D_004_Floor_01_1F_02', 1), piece('P_D_004_Wall_01_1F_02', 2)])
    assert done and any('does not fit' in line for line in said)
    box, names = box_of(tmp_path / 'models' / 'chamber.sinnoh.glb')
    assert sorted(names) == ['m_P_D_004_Floor_01_1F_02', 'm_P_D_004_Wall_01_1F_02']
    assert abs(box[0] - 0.0) < 1e-4 and abs(box[1] - 12.0) < 1e-4      # the plan's own shape, not the room's


def test_a_room_with_no_wall_picture_dresses_nothing_and_says_so(tmp_path):
    done, said, _ = made(tmp_path, ['#' * 12] + ['#' + '.' * 10 + '#'] * 2 + ['#' * 12], [piece('P_D_004_Floor_01_1F_02', 1)])
    assert not done and any('no wall' in line for line in said) and not (tmp_path / 'models' / 'chamber.sinnoh.glb').exists()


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
    box, names = box_of(tmp_path / 'models' / 'lost.sinnoh.glb')
    assert asked == ['prefab_map/d17r0102'] and sorted(names) == ['m_P_D_021_Floor_02', 'm_P_D_021_Wall_01']
    assert abs(box[0]) < 1e-4 and abs(box[1] - 4.0) < 1e-4      # the plan's cells and the blocks beside them, not the room's 8


def test_every_set_the_layers_name_has_its_room_but_the_villa():
    """The villa is a house front (a piece on house cells), not a floor and a wall: no maker yet."""
    assert {pieces for _, pieces, _ in dress2.RULES} - set(sinnoh_dress.SETS) == {'villa'}
