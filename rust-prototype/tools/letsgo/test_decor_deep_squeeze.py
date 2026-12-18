"""Celadon's Gym row (BUG-c2364d7b, decided option A): the row of decor houses beside the Gym is 4.4 deep in the model (z 29.75..34.16) and the cells FireRed
blocks behind the Gym are 3 rows (27..29); the Gym's move (-0.45, -3.348) carries the row to z 26.4..30.81, 12 cells of which are the open road row 30. The 15%
squeezes (pinned at the south end the heuristic picks) leave row 30 covered; a deeper squeeze pinned at the north end lands inside the blocked rows. Boxes
are the real ones measured on the 1.1.0 files (fixer3-runs/celadon-houses-cause.md); the map is made up."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_stage2_rules import rows_map  # noqa: E402


def scene():
    tiles = ['.' * 24 for _ in range(36)]
    for z in range(26, 30):
        tiles[z] = 'X' * 24                              # the blocked band behind the Gym (rows 26..29); row 30 is the road under its door
    fm = rows_map('celadon', tiles)

    def part(key, box):
        return dict(key=key, kind='building', bbox=box, path='town/x', tris=[], centre=((box[0] + box[1]) / 2, (box[2] + box[3]) / 2))
    gym = [part((1, 0), (7.88, 15.02, 29.9, 34.16))]
    row = [part((2, 0), (3.9, 7.88, 29.75, 34.16)), part((2, 1), (15.02, 19.0, 29.75, 34.16))]
    carrier = dict(entry=(11, 30), boxes=[gym[0]['bbox']], cover=set(), src=(11.0, 33.3), dst=(10.55, 29.952), k=1.0, axis=(1.0, 1.0), own=True)
    return fm, gym, row, carrier


def cells_not_blocked(fm, box):
    return [c for c in area_rules.footprint_cells(box) if fm['tiles'][c[1]][c[0]] != 'X']


def test_the_gym_row_is_left_out_by_the_15_percent_squeezes_and_lands_by_the_deep_ones():
    fm, gym, row, carrier = scene()
    gone = {p['key'] for p in row}
    why = []
    assert area_rules.decor_houses(gym + row, fm, gone, {(1, 0)}, [], [carrier], set(), set(), why) == (set(), {}), 'today: left out whole'
    assert why and 'refuse' in why[0][0], why
    stay, follow = area_rules.decor_houses(gym + row, fm, gone, {(1, 0)}, [], [carrier], set(), set(), deep=True)
    assert stay == set() and set(follow) == gone, (stay, follow)
    f = follow[(2, 0)]
    assert f['squeeze'] is not None and f['squeeze'][0] == 'z' and f['squeeze'][1] in (0.8, 0.75), f
    assert cells_not_blocked(fm, tuple(f['box'])) == [], 'nothing of it on a cell one walks on'
    assert f['box'][2] >= 26.0, f


def test_the_deep_steps_are_for_the_named_maps_only_and_come_after_the_15_percent_ones():
    assert area_rules.DECOR_DEEP_MAPS == ('celadon',)
    assert [f for _, f in area_rules.SQUEEZES] == [0.95, 0.9, 0.85, 0.95, 0.9, 0.85]
    assert [f for _, f in area_rules.DEEP_SQUEEZES] == [0.8, 0.75, 0.8, 0.75]


def test_the_setup_row_names_celadon_the_only_map_with_deep_steps():
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'celadon-gym-row-squeezes-into-the-blocked-rows.json'), encoding='utf-8'))
    assert row['areas'] == list(area_rules.DECOR_DEEP_MAPS) and row['at'] == '1.2.0'
