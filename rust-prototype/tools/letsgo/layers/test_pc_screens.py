"""Card pc-light-square: the PC's light is drawn on the drawn monitor's own screen, by its model (pc_screen.rs `screen_rank`). Every
laid PC map holds such a screen mesh in its zone's pieces or room; one whose computer has no screen piece of its own lights nothing.
Read from a made world (FIRERED_MADE_WORLD) and its world.json (FR3D_WORLD_JSON)."""
import glob
import json
import os
import struct

import pytest

MB_PC = 0x83
NO_SCREEN = {'cinnabar_lab_experiment_room'}     # its monitors wear their pictures painted on: no screen piece


def is_screen(material):
    name = material[3:] if material.startswith('bm_') else material
    return name.startswith(('pc02_', 'screen01_'))


def screens(path):
    with open(path, 'rb') as f:
        data = f.read()
    j = json.loads(data[20:20 + struct.unpack_from('<I', data, 12)[0]])
    return [m.get('name', '') for m in j.get('materials', []) if is_screen(m.get('name', ''))]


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
                files = {os.path.join(world, p['model']) for p in json.load(f)['pieces']}
            if not any(screens(p) for p in sorted(files | {models + '.glb'}) if os.path.isfile(p)):
                without.append(place)
    assert len(seen) >= 26, sorted(seen)      # (the Centers' upper floors are not laid)
    assert set(without) <= NO_SCREEN, sorted(without)
