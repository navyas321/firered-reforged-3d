"""BUG-dd23d64c: a stand-in is drawn without the big sign that names the Let's Go building it is (import_letsgo_field.standin_signs, CE-6's
building-sign materials: Cerulean's Bike Shop sign, town004_00_obj/house/bikeshop_kanban, hangs under the house node with the Bike Shop's
walls). 0.20.5 drew it on Route 16's house at (10, 5), a stand-in of town004_00's com_doorway.

The first test runs anywhere, on made-up parts. The census reads an import (FIRERED_LETSGO_ASSETS: the folder that holds letsgo/scenery.json)
and is skipped without one: no stand-in's scene draws a building-sign material, and a building's own sign stays on its own building.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as imp  # noqa: E402
import scenery_kinds  # noqa: E402
import world_fit  # noqa: E402

SIGN = 'signboard01_03_area04'      # letsgo_kinds.json building_signs: the Bike Shop's big sign
TRI = ((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0))


def test_a_stand_ins_building_sign_is_left_out_and_nothing_else():
    assert scenery_kinds.is_building_sign(SIGN) and scenery_kinds.kind(SIGN) == 'building', 'a building part: building_of takes it'
    parts = [dict(key=(1, 0), tris=[('house01_01_area04', TRI)] * 3),                   # a wall
             dict(key=(2, 0), tris=[(SIGN, TRI)] * 4),                                  # the sign
             dict(key=(3, 0), tris=[(SIGN, TRI), ('window01_com', TRI)]),               # a part of sign and window: a window, not the sign
             dict(key=(4, 0), tris=[(SIGN, TRI)])]                                      # a sign the building does not take
    assert imp.standin_signs(parts, {(1, 0), (2, 0), (3, 0)}) == {(2, 0)}
    assert imp.standin_signs(parts, {(1, 0), (3, 0)}) == set()


def placed_scenes(man, mid):
    """(building record, its scene file) of each building a map draws: the k-th building placed (not drawn by another's) is <map>_<k>.glb."""
    fit = man[mid].get('fit') or {}
    placed = [b for b in fit.get('buildings', []) if not b.get('shared')]
    files = {os.path.basename(sc['path']) for sc in man[mid]['scenes'] if sc.get('building')}
    return [(b, f'{mid}_{k}.glb') for k, b in enumerate(placed) if f'{mid}_{k}.glb' in files]


def test_no_stand_in_draws_a_building_sign():
    import pytest
    assets = os.environ.get('FIRERED_LETSGO_ASSETS')
    if not assets or not os.path.exists(os.path.join(assets, 'letsgo', 'scenery.json')):
        pytest.skip('no import named (FIRERED_LETSGO_ASSETS)')
    root = os.path.join(assets, 'letsgo')
    man = json.load(open(os.path.join(root, 'scenery.json'), encoding='utf-8'))
    signed, own_signs = [], []
    for mid in sorted(man):
        for b, f in placed_scenes(man, mid):
            n = sum(1 for _, mat, _ in world_fit.glb_triangles(os.path.join(root, f), materials=True) if mat and scenery_kinds.is_building_sign(mat))
            if n and not b.get('own'):
                signed.append((mid, b['tile'], b['model'], b['door'], n))
            elif n:
                own_signs.append((mid, b['tile'], b['model'], b['door'], n))
    print('own buildings with their sign:', own_signs)
    assert not signed, 'stand-ins that draw a building sign: %s' % signed
