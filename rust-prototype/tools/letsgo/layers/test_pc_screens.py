"""Card pc-light-square: the PC's light is drawn on the drawn monitor's own screen, by its model (pc_screen.rs `screen_rank`). Every
laid PC map holds such a screen mesh in its zone's pieces or room; one whose computer has no screen piece of its own lights nothing.
Read from a made world (FIRERED_MADE_WORLD) and its world.json (FR3D_WORLD_JSON)."""
import glob
import json
import math
import os
import struct

import pytest

MB_PC = 0x83
REACH = 2.      # pc_screen.rs: how far from the PC's cell its screen may stand
# Their monitors wear their pictures painted on: no screen piece (the research room's one lit screen is another's, 3 cells off).
NO_SCREEN = {'cinnabar_lab_experiment_room', 'cinnabar_lab_research_room'}


def is_screen(material):
    name = material[3:] if material.startswith('bm_') else material
    return name.startswith(('pc02_', 'screen01_'))


def screens(path):
    """[(x, z)] of the middles of a made .glb's screen meshes, in its own cells."""
    with open(path, 'rb') as f:
        data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    out = []
    for node in j.get('nodes', []):
        if 'mesh' not in node:
            continue
        t = node.get('translation', [0, 0, 0])
        for part in j['meshes'][node['mesh']]['primitives']:
            if is_screen(j['materials'][part['material']].get('name', '')):
                box = j['accessors'][part['attributes']['POSITION']]
                out.append(tuple((box['min'][i] + box['max'][i]) / 2 + t[i] for i in (0, 2)))
    return out


def stood(piece, at):
    """A point (x, z) of a piece's own model where the piece stands it (world_zone.rs `heals`' turn)."""
    turn = math.radians(piece.get('turn', 0))
    x, z = at[0] * piece.get('scale', [1, 1, 1])[0], at[1] * piece.get('scale', [1, 1, 1])[2]
    return (piece['at'][0] + x * math.cos(turn) + z * math.sin(turn), piece['at'][2] - x * math.sin(turn) + z * math.cos(turn))


def test_a_screens_name_is_its_picture_or_its_light():
    assert [is_screen(n) for n in ('pc02_r025r01', 'bm_pc02_01', 'screen01_t009r01', 'pc01_r025r01', 'bm_pc01_01')] == [True, True, True, False, False]


@pytest.mark.skipif(not (os.environ.get('FIRERED_MADE_WORLD') and os.environ.get('FR3D_WORLD_JSON')), reason='no made world named')
def test_every_laid_pc_has_a_screen_to_light():
    world = os.environ['FIRERED_MADE_WORLD']
    with open(os.environ['FR3D_WORLD_JSON'], encoding='utf-8') as f:
        pcs = {m['id'] for m in json.load(f)['maps'] if MB_PC in m['behaviors']}
    seen, without = set(), []
    for path in glob.glob(os.path.join(world, 'layers', '*.json')):
        if path.endswith('lights.json'):
            continue
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        for each in [layer] + layer.get('also', []):
            place = each.get('firered', layer.get('firered'))
            if place not in pcs:
                continue
            seen.add(place)
            models = os.path.join(world, 'models', layer['zone'])
            with open(models + '.json', encoding='utf-8') as f:
                pieces = json.load(f)['pieces']
            found = screens(models + '.glb') if os.path.isfile(models + '.glb') else []
            for piece in pieces:
                own = os.path.join(world, piece['model'])
                found += [stood(piece, at) for at in screens(own)] if os.path.isfile(own) else []
            cells = [each['pc']['cell']] if each.get('pc') else [a['cell'] for a in each.get('acts', []) if a.get('behavior') == MB_PC]
            assert cells, place
            if not any(math.dist((x + .5, z + .5), at) <= REACH for x, z in cells for at in found):
                without.append(place)
    assert len(seen) >= 26, sorted(seen)      # (the Centers' upper floors are not laid)
    assert set(without) <= NO_SCREEN, sorted(without)
