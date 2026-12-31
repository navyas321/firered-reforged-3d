"""BUG-5e1a7c31: every one of FireRed's 16 dolls (LORELEI's house 14, COPYCAT's 2) against the made house's own pieces, by the game's rest rule
(world_zone.rs `rest_top`, mirrored by seen.rested): it stands on a drawn face out to its edge, in no wall or piece, in no other doll, and a
cell RED stands on sees it. The made houses are read from a made world (FIRERED_MADE_WORLD) and its world.json (FR3D_WORLD_JSON)."""
import glob
import json
import math
import os

import numpy as np
import pytest

from layers import seen

HALF = 0.2      # cells: half of people_models.rs DOLL_SIZE, a doll's largest measure
HOUSES = ('four_island_lorelei_house', 'saffron_copycat_2f')


def face_under(triangles, x, z, top):
    """The height of the highest drawn face under (x, z) that is not over `top`; None where there is none."""
    a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
    d = (b[:, 2] - c[:, 2]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 2] - c[:, 2])
    flat = np.abs(d) < 1e-9
    d = np.where(flat, 1, d)
    u = ((b[:, 2] - c[:, 2]) * (x - c[:, 0]) + (c[:, 0] - b[:, 0]) * (z - c[:, 2])) / d
    v = ((c[:, 2] - a[:, 2]) * (x - c[:, 0]) + (a[:, 0] - c[:, 0]) * (z - c[:, 2])) / d
    w = 1 - u - v
    y = u * a[:, 1] + v * b[:, 1] + w * c[:, 1]
    y = y[~flat & (u >= -1e-6) & (v >= -1e-6) & (w >= -1e-6) & (y <= top)]
    return float(y.max()) if len(y) else None


def faults(dolls, triangles):
    """[(who, what)] of `dolls` [(who, (x, y, z))] against the drawn `triangles` (n, 3, 3)."""
    out = []
    low, high = triangles.min(1), triangles.max(1)
    for n, (who, (x, y, z)) in enumerate(dolls):
        under = [face_under(triangles, x + dx, z + dz, y + 0.05) for dx, dz in ((0, 0), (-HALF, 0), (HALF, 0), (0, -HALF), (0, HALF))]
        if any(u is None or abs(u - y) > 0.05 for u in under):
            out.append((who, 'not on a face out to its edge: %s under %.2f' % ([None if u is None else round(u, 2) for u in under], y)))
        box_lo, box_hi = np.array([x - HALF / 2, y + 0.05, z - HALF / 2]), np.array([x + HALF / 2, y + 2 * HALF, z + HALF / 2])
        if ((high > box_lo) & (low < box_hi)).all(1).any():
            out.append((who, 'inside a wall or a piece'))
        out += [(who, 'inside %s' % other) for other, (a, b, c) in dolls[n + 1:] if math.hypot(x - a, z - c) < 2 * HALF and abs(y - b) < 2 * HALF]
    return out


def square(x0, x1, z0, z1, y):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return [(a, b, c), (a, c, d)]


def test_a_doll_off_its_edge_in_a_piece_or_in_another_is_named():
    table = np.array(square(0, 2, 0, 2, 0.7), float)
    assert faults([('a', (0.5, 0.7, 0.5)), ('b', (1.5, 0.7, 0.5))], table) == []
    assert [who for who, _ in faults([('over', (1.95, 0.7, 0.5))], table)] == ['over']
    assert [who for who, _ in faults([('floating', (0.5, 1.0, 0.5))], table)] == ['floating']
    assert faults([('a', (0.5, 0.7, 0.5)), ('b', (0.7, 0.7, 0.5))], table) == [('a', 'inside b')]
    with_board = np.concatenate([table, np.array(square(0.4, 0.6, 0.4, 0.6, 0.9), float)])
    assert faults([('sunk', (0.5, 0.7, 0.5))], with_board) == [('sunk', 'inside a wall or a piece')]


def test_the_fourth_wall_hides_nothing_in_the_layers_reading(tmp_path, monkeypatch):
    (tmp_path / 'models').mkdir()
    (tmp_path / 'models' / 'z.glb').write_bytes(b'')
    wall = np.array(square(0, 1, 0, 1, 1.0), float)
    monkeypatch.setattr(seen.unseen, 'parts', lambda path: [('wall01', wall), ('wall01_fourthwall', wall)])
    assert seen.drawn(str(tmp_path), 'z')[1] == ['wall01', 'wall01']


@pytest.mark.skipif(not (os.environ.get('FIRERED_MADE_WORLD') and os.environ.get('FR3D_WORLD_JSON')), reason='no made world named')
def test_all_sixteen_dolls_stand_on_the_made_houses_own_pieces_and_are_seen():
    world = os.environ['FIRERED_MADE_WORLD']
    with open(os.environ['FR3D_WORLD_JSON'], encoding='utf-8') as f:
        maps = {m['id']: m for m in json.load(f)['maps']}
    counted, wrong = 0, []
    for path in glob.glob(os.path.join(world, 'layers', '*.json')):
        with open(path, encoding='utf-8') as f:
            layer = json.load(f)
        house = layer.get('firered')
        if house not in HOUSES:
            continue
        with open(os.path.join(world, 'zones', os.path.basename(path)), encoding='utf-8') as f:
            zone = json.load(f)
        with open(os.path.join(world, 'models', zone['zone'] + '.json'), encoding='utf-8') as f:
            tops = json.load(f)
        dolls, people = [], []
        triangles, names = seen.drawn(world, zone['zone'])
        solid = triangles[[not n.endswith('_fourthwall') for n in names]]
        for n, npc in enumerate(maps[house]['npcs'], 1):
            if npc.get('script', '').endswith('_EventScript_Doll'):
                who, cell = '%s %s' % (house, npc['graphics'].replace('OBJ_EVENT_GFX_', '')), layer['cells']['npc:%d' % n]
                stand = seen.rested(tops, zone['cells'], zone.get('heights'), cell, 'creature', True, layer.get('shown', {}).get('npc:%d' % n), solid)
                dolls.append((who, stand))
                people.append((who, cell, 'creature', stand))
        counted += len(dolls)
        wrong += faults(dolls, triangles)
        walked = seen.sightline.walked_of(zone['cells'])
        wrong += [(who, 'seen from no cell, behind %s' % before)
                  for who, _, _, before in seen.hidden(people, walked, zone.get('heights'), triangles, names, house, zone.get('cameras') or ())]
    assert counted == 16
    assert not wrong, '\n'.join('%s: %s' % w for w in wrong)
