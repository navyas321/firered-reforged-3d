"""BUG-023393bd: FireRed's brown wooden posts and rails are fences on every map, so the fence rule takes them; four cells of Viridian Forest and more elsewhere
were called rock and passed over."""
import json
import os

import pytest

import area_rules
import fence_plan
import game_data


def test_every_post_and_rail_cell_of_every_map_is_the_fence_rules():
    path = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    other = []
    for fm in json.load(open(path, encoding='utf-8'))['maps']:
        if fm.get('indoor'):
            continue
        fences = fence_plan.fence_cells(fm)
        for z, row in enumerate(fm['tiles']):
            for x, c in enumerate(row):
                if c == 'X' and area_rules.line_kind(fm, x, z) in ('fence',) + area_rules.POSTS:
                    if (x, z) not in fences and area_rules.fill_kind(fm, x, z) not in ('tree', 'sign'):
                        other.append((fm['id'], x, z))
    assert not other, other[:8]
