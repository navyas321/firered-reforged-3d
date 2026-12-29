"""The sand way of the mountain tops against FireRed's own maps, where the game data stands beside the tree. It stands outside
world/: the world's code names no FireRed file (test_world_reads_no_firered.py)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'world'))
import added_cells  # noqa: E402


def firered_maps():
    """FireRed's own maps by id, from the game data beside the tree (the test is skipped where there is none)."""
    import json
    from pathlib import Path
    found = sorted(Path(__file__).resolve().parents[3].parent.glob('game-data/*/data/world.json'))
    if not found:
        pytest.skip('no game data beside the tree')
    return {m['id']: m for m in json.loads(found[-1].read_text(encoding='utf-8'))['maps']}


def test_the_rows_places_are_every_place_with_a_mountain_top_that_wears_sand():
    import json
    from pathlib import Path
    maps = firered_maps()
    row = json.loads((Path(__file__).resolve().parents[3] / 'installer/recipes/letsgo_world/sand-way-by-tile.json').read_text(encoding='utf-8'))
    wears = lambda m: any(b == 0x0C and not (word >> 10) & 3 and any((word & 0x3FF) in added_cells.MOUNTAIN_SAND.get(t, ()) for t in m.get('tilesets') or ())
                          for word, b in zip(m['cells'], m['behaviors']))
    assert sorted(row['areas']) == sorted(name for name, m in maps.items() if wears(m))


def test_mt_embers_walked_sand_cells_are_sand():
    maps = firered_maps()
    fm = maps['mt_ember_exterior']
    width = len(fm['tiles'][0])
    sand = [i for i, (word, b) in enumerate(zip(fm['cells'], fm['behaviors'])) if b == 0x0C and not (word >> 10) & 3
            and word & 0x3FF in (0x2C1, 0x37C, 0x37D, 0x37E, 0x384, 0x385, 0x386, 0x38C, 0x38D, 0x38E, 0x390, 0x391, 0x392, 0x393)]
    assert len(sand) >= 300
    assert {added_cells._ground(fm, {'width': width, 'kind': 'route'}, i % width, i // width) for i in sand} == {'sand'}
