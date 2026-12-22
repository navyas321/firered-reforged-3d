"""harbour-doors (BUG-28d7231e): FireRed's nine Sevii landings have a harbour hall five cells wide, an orange striped roof and a grey-blue wall with a red mark on
red steel frames over the water, walked into from the north. Let's Go has none, so it is made by rule in FireRed's cells (R15). Made maps, no game file."""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules
import import_letsgo_field as imp

HERE = os.path.dirname(os.path.abspath(__file__))


def hall_map(rows, at):
    return dict(tiles=list(rows), warps=[dict(at=list(at), map='two_island_harbor')]), dict(at=list(at), cells=[at])


def test_the_hall_stands_on_the_five_blocked_cells_below_the_way_in():
    fm, e = hall_map(['.........', '.........', '..XXXXX..', '..XXXXX..', '..XXXXX..', '.........'], (4, 1))
    assert imp.harbour_hall_block(fm, e) == (2, 6, 2, 4, False)


def test_a_narrow_first_row_is_the_porch_and_a_hall_off_the_map_is_still_whole():
    fm, e = hall_map(['.........', '.........', '...XXX...', '..XXXXX..', '..XXXXX..', '.........'], (4, 1))
    assert imp.harbour_hall_block(fm, e) == (2, 6, 3, 4, True)
    fm, e = hall_map(['.........', '.........', '...XXX...'], (4, 1))      # One Island: the map ends below the porch
    assert imp.harbour_hall_block(fm, e) == (2, 6, 3, 5, True)


def test_the_made_hall_is_open_to_the_north_and_named_for_the_games_fade(tmp_path):
    fm, e = hall_map(['.........', '.........', '..XXXXX..', '..XXXXX..', '..XXXXX..', '.........'], (4, 1))
    scenes, cells = imp.harbour_halls(str(tmp_path), 'made_up', fm, [e], lambda x, z: 0.0)
    assert [s['path'] for s in scenes] == ['letsgo/made_up_harbour_hall_0.glb']
    assert cells == {(x, z) for x in range(2, 7) for z in range(2, 5)}
    tris = harbour_rules.triangles_uv(str(tmp_path / 'made_up_harbour_hall_0.glb'))
    assert tris and all(m.startswith(('hall_', 'roof_')) for m, _, _ in tris), sorted({m for m, _, _ in tris})
    pts = [v for _, t, _ in tris for v in t]
    roof = [v for m, t, _ in tris for v in t if m.startswith('roof_')]
    assert abs(min(v[0] for v in roof) - 1.5) < 0.01 and abs(max(v[0] for v in roof) - 6.5) < 0.01, 'five cells wide'
    assert min(v[0] for v in pts) < 1.3 and max(v[0] for v in pts) > 6.7, 'the steel frames stand over the water beside it'
    # nothing but the dark inside stands in the doorway, in the north face at the way in's column, at head height
    in_door = [(m, t) for m, t, _ in tris if all(3.55 < v[0] < 4.45 and 0.1 < v[1] < 1.5 and v[2] < 1.55 for v in t)]
    assert not in_door, in_door
    assert any(m == 'hall_dark' and min(v[0] for v in t) <= 3.5 + 0.01 for m, t, _ in tris)


def test_only_a_door_into_a_harbour_room_is_a_harbour_entry():
    fm = dict(warps=[dict(at=[4, 3], map='two_island_harbor'), dict(at=[1, 1], map='two_island_house')])
    assert imp.harbour_entry(fm, dict(at=(4, 3)))
    assert not imp.harbour_entry(fm, dict(at=(1, 1)))


def test_on_all_nine_of_firereds_harbours_the_hall_stands_over_no_walked_cell():
    import register_areas
    try:
        maps = register_areas.world()
    except FileNotFoundError as e:
        pytest.skip(str(e))
    with open(os.path.join(HERE, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'the-ferry-harbours-are-halls.json'), encoding='utf-8') as fh:
        nine = json.load(fh)['areas']
    assert len(nine) == 9
    for mid in nine:
        fm = maps[mid]
        at = next(w['at'] for w in fm['warps'] if w['map'].endswith('_harbor'))
        x0, x1, z0, z1, porch = imp.harbour_hall_block(fm, dict(at=at, cells=[at]))
        on = [(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1) if z < len(fm['tiles'])]
        assert all(fm['tiles'][z][x] == 'X' for x, z in on), mid


def test_the_importer_makes_the_hall_and_gives_the_harbour_no_house():
    src = open(imp.__file__, encoding='utf-8').read()
    assert "and not harbour_entry(fm, e)]" in src
    made = src.index('harbour_halls(out, mid, fm,')
    assert made < src.index('doorless = doorless_houses.build(mid, fm, all_entries, occupied,') < src.index("heights['fill'] = area_rules.cave_fill_left(cave, area_rules.fill(")
