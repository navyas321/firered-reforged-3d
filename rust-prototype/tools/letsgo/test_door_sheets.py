"""BUG-c8f5c8c9: a door, a doorway's sheet, a gate leaf or a cave's gate is drawn from both sides (scenery_kinds.is_door_sheet,
gf2glb.two_sided). On 0.20.5's files 294 such materials of 61 maps were drawn from one side (doorway01_com 122, cavegate01_01/02_com 82,
gate01_01/03/04/05_com 81, and the Gym's, the Center's and Route 22's own): from behind, a gate's back or a doorway seen from inside its
cut-away building showed nothing.

The rule tests run anywhere. test_every_door_sheet_of_an_import_is_two_sided reads an import (FIRERED_LETSGO_ASSETS: the folder that holds
letsgo\\scenery.json) and is skipped without one: 0.20.5's own fails it.
"""
import json
import os
import struct
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gf2glb, scenery_kinds  # noqa: E402

SHEETS = ['doorway01_com', 'cavegate01_01_com', 'cavegate01_02_com', 'gate01_01_com', 'gate01_05_com', 'bldg_gym_doorway01_com',
          'bldg_gym_door01_com', 'bldg_pc_door01_com', 'road022_door01_01', 'door05_area09', 'door06_area06']
SOLID = ['bldg_pc_wall01_com', 'stone01_area01', 'ground01_area02', 'tree01_leaf', 'fence01_com', None]


def mat(name, cull=0):
    return dict(name=name, values={'CullMode': cull}, switches={}, colors={})


def test_a_door_doorway_gate_or_cave_gate_is_a_sheet():
    assert all(scenery_kinds.is_door_sheet(n) for n in SHEETS)
    assert not any(scenery_kinds.is_door_sheet(n) for n in SOLID)


def test_a_door_sheet_is_drawn_from_both_sides_and_nothing_else_changes():
    for n in SHEETS:
        assert gf2glb.two_sided(mat(n), False), n
    for n in SOLID:
        assert not gf2glb.two_sided(mat(n), False), n
        assert gf2glb.two_sided(mat(n), True), 'a cut-out, as before'
        assert gf2glb.two_sided(mat(n, cull=2), False), "a material Let's Go draws unculled, as before"


def glb_materials(path):
    with open(path, 'rb') as f:
        head = f.read(20)
        if len(head) < 20 or head[:4] != b'glTF':
            return []
        return json.loads(f.read(struct.unpack('<I', head[12:16])[0])).get('materials', [])


def test_every_door_sheet_of_an_import_is_two_sided():
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets or not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')):
        pytest.skip('no import named (FIRERED_LETSGO_ASSETS)')
    root = os.path.join(assets, 'letsgo')
    released = ('pallet_', 'route1_')      # tools/letsgo_released made these, byte for byte as released
    one = []
    for n in sorted(os.listdir(root)):
        if n.endswith('.glb') and not n.startswith(released):
            one += ['%s %s' % (n, m.get('name')) for m in glb_materials(os.path.join(root, n))
                    if scenery_kinds.is_door_sheet((m.get('name') or '').split('|')[0]) and not m.get('doubleSided')]
    assert not one, '%d door sheet(s) drawn from one side: %s' % (len(one), one[:12])
