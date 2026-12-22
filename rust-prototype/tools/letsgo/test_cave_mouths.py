"""BUG-2ade1ce1: every cave mouth under the sky in world.json has one flat floor before it."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import area_rules  # noqa: E402
import game_data  # noqa: E402

RES = 2


def test_every_outdoor_cave_mouth_gets_one_flat_floor():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    seen = []
    for fm in world.values() if isinstance(world, dict) else world:
        if fm.get('map_type') in ('MAP_TYPE_UNDERGROUND', 'MAP_TYPE_INDOOR'):
            continue
        w, h = len(fm['tiles'][0]), len(fm['tiles'])
        doors = [tuple(p['at']) for p in fm.get('warps', []) if fm['behaviors'][p['at'][1] * w + p['at'][0]] == 0x60]
        if not doors:
            continue
        grid = [[0.02 * j for _ in range(w * RES)] for j in range(h * RES)]      # a slope everywhere: a torn ramp in every mouth
        laid = area_rules.lay_cave_mouths(fm, [[False] * (w * RES) for _ in range(h * RES)], grid, RES)
        for x, z in doors:
            values = {round(grid[j][i], 6) for j in range(z * RES, (z + 1) * RES) for i in range(x * RES, (x + 1) * RES)}
            if len(values) == 1:
                seen.append((fm['id'], x, z))
    assert {('route10', 8, 19), ('route10', 8, 57)} <= set(seen), seen
    assert len(seen) >= 30, len(seen)


def test_the_holed_ground_in_the_arch_beside_the_door_comes_down_with_the_mouth():
    """BUG-7641b5a8 (Route 10's tan block behind the sign): the game draws the holed samples of the arch cell beside the door at the grid's height, 0.5 over the floor."""
    fm = dict(id='made_up', tiles=['XX.XX', '.....', '.....'], behaviors=[0, 0, 0x60, 0, 0] + [0] * 10, warps=[dict(at=[2, 0])])
    grid = [[0.0] * 10 for _ in range(6)]
    holes = [[False] * 10 for _ in range(6)]
    grid[0][2] = grid[0][3] = 0.5
    holes[0][2] = True
    grid[0][6], holes[0][6] = 1.0, True      # a cliff's height: it stays
    laid = area_rules.lay_cave_mouths(fm, [[False] * 10 for _ in range(6)], grid, RES, holes=holes)
    assert grid[0][2] == 0.0 and (2, 0) in laid, grid[0]
    assert grid[0][3] == 0.5 and grid[0][6] == 1.0, 'ground the model draws, and a cliff, keep their heights: %s' % grid[0]


def test_a_door_at_the_top_of_a_slope_keeps_the_level_of_the_cell_before_it():
    """Route 23's way into Victory Road: up a slope no height is the commonest, and the lowest of the tie sank the door 0.68 below the gate's floor."""
    fm = dict(id='made_up', tiles=['X.X'] * 4, behaviors=[0, 0x60, 0] + [0] * 9, warps=[dict(at=[1, 0])])
    grid = [[1.2 - 0.2 * (j // RES)] * 6 for j in range(4 * RES)]
    area_rules.lay_cave_mouths(fm, [[False] * 6 for _ in range(4 * RES)], grid, RES)
    assert grid[0][2] == grid[RES][2] == 1.0, [grid[j][2] for j in range(4 * RES)]
