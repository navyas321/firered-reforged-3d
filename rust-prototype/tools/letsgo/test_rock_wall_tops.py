"""BUG-9f535b9a: before the Trainer Tower FireRed's mounds are bare tan rock; ours were one sheet of lawn with the walked ground sunk in it as
dark pits. The lid of a cell FireRed draws as rock wears rock, on a map of grass too. A made-up map; the last test runs the ground step to its end and needs Let's Go's files."""
import json
import os
import struct

import pytest
from PIL import Image

import stand_in


def _lid(x, z):
    return [(x + dx, 1.0, z + dz) for dx, dz in ((-.5, -.5), (-.5, .5), (.5, .5), (.5, -.5))]


def test_the_lid_of_a_rock_cell_wears_rock_and_a_trees_keeps_its_grass(tmp_path):
    fm = dict(tiles=['XXXXX.'], tilesets=['primary/general', 'secondary/sevii_islands_67'], cells=[0x71, 0x14, 0x75, 0x15, 0x1c, 0x1])
    faces = dict(top=[_lid(x, 0) for x in range(5)])
    for name, colour in (('grass', (0, 200, 0)), ('rock', (180, 140, 100))):
        Image.new('RGB', (16, 16), colour).save(tmp_path / (name + '.png'))
    pictures = dict(top=str(tmp_path / 'grass.png'), floor_rock=str(tmp_path / 'rock.png'))
    rates = dict(top=0.5, floor_rock=0.25)
    stand_in.rock_tops(fm, faces, pictures, rates)
    assert [q[0][0] + .5 for q in faces['top@rock']] == [0, 2], 'the two mountain cells'
    assert [q[0][0] + .5 for q in faces['top']] == [1, 3, 4] and pictures['top'].endswith('grass.png')
    assert pictures['top@rock'].endswith('rock.png') and rates['top@rock'] == 0.25
    out = tmp_path / 'ground.glb'
    stand_in.write_faces(str(out), faces, pictures, rates)
    data = out.read_bytes()
    j = json.loads(data[20:20 + struct.unpack('<I', data[12:16])[0]])
    assert [m['name'] for m in j['materials']] == ['sevii_top', 'sevii_top'], 'the material keeps the name the game knows as made rock'


@pytest.mark.skipif(not os.path.isdir(os.environ.get('FIRERED_LETSGO_ROMFS') or ''), reason="needs Let's Go's files (FIRERED_LETSGO_ROMFS)")
def test_the_trainer_towers_ground_step_runs_to_its_end_with_rock_lids(tmp_path):
    import import_letsgo_field as field
    maps = field.world()
    mid = 'seven_island_trainer_tower'
    fm = maps[mid]
    area, name = stand_in.donor(fm)
    (tmp_path / 'work').mkdir()
    models = field.Models(os.environ['FIRERED_LETSGO_ROMFS'], str(tmp_path / 'work'))
    rec = models.get(area, name, (0.0, 0.0, field.SCALE))
    field.sevii_ground(mid, fm, models, rec, lambda x, z: 0.0, str(tmp_path), log=lambda *a: None, maps=maps)
    data = (tmp_path / (mid + '_ground.glb')).read_bytes()
    j = json.loads(data[20:20 + struct.unpack('<I', data[12:16])[0]])
    meshes = {m['name']: m['primitives'][0]['material'] for m in j['meshes']}
    assert 'top@rock' in meshes and j['materials'][meshes['top@rock']]['name'] == 'sevii_top', sorted(meshes)
