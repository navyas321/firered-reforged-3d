"""BUG-9f535b9a on Let's Go's own maps: FireRed's rock stairs (MB_ROCK_STAIRS) there have no stair piece; they take the islands' two treads a cell.
usage: python -m pytest test_kanto_steps.py"""
import json
import os

import pytest

import game_data
import stand_in

HERE = os.path.dirname(os.path.abspath(__file__))


def _map(tmp=None):
    b = [0] * 9
    b[4] = stand_in.MB_ROCK_STAIRS
    return dict(tiles=['...'] * 3, behaviors=b, cells=[0] * 9)


def test_a_stair_cell_of_a_lets_go_map_takes_two_treads(tmp_path):
    path = str(tmp_path / 'steps.glb')
    assert stand_in.write_steps(path, _map(), lambda x, z: 0.5 * max(0.0, 1.5 - z)) == 2
    assert os.path.getsize(path) > 0
    flat = dict(_map(), behaviors=[0] * 9)
    assert stand_in.write_steps(str(tmp_path / 'none.glb'), flat, lambda x, z: 0.0) == 0 and not os.path.exists(str(tmp_path / 'none.glb'))


def test_every_rock_stair_cell_of_every_outdoor_map_has_its_treads():
    path = game_data.data_file('world.json', os.path.join(HERE, '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    seen = 0
    for m in json.load(open(path, encoding='utf-8'))['maps']:
        if m.get('indoor') or m.get('map_type') == 'MAP_TYPE_UNDERGROUND':
            continue
        cells = [i for i, b in enumerate(m.get('behaviors') or []) if b == stand_in.MB_ROCK_STAIRS]
        treads, _ = stand_in.rock_steps(m, lambda x, z: 0.0)
        assert len(treads) == 2 * len(cells), m['id']
        seen += len(cells)
    assert seen > 200, seen
