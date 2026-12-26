"""A waterfall is Let's Go's own: its cave water's falling sheet, laid over FireRed's fall cells."""
import json
import os

import pytest

from world import made_effects
import made_ice
import make_zone


def _zone():
    """Cape Brink's fall in small: three cells wide and three long, from water at 3.0 down to water at 1.5."""
    return dict(zone='isle', kind='town', cells=['~~~~~', '.....', '.....', '.....', '~~~~~'], floor=['ggggg', ' aaa ', ' aaa ', ' aaa ', 'ggggg'],
                floor_kinds={'g': 'grass', 'a': 'waterfall'}, heights=[[300] * 5, [331, 275, 275, 275, 331], [225] * 5, [175] * 5, [150] * 5])


def test_a_fall_s_row_says_where_it_tops_and_lands():
    """The block's two lines, from the water above (north edge) to the water below (south edge); nothing of the file is stretched."""
    rows = made_effects.falls_rows(_zone())
    assert [(r['name'], r['file'], r['at'], r['turn']) for r in rows] == [(made_effects.FALL, made_effects.FALL_FILE, [2.5, 1.5, 2.5], 0.0)]
    assert (rows[0]['top'], rows[0]['foot'], rows[0]['wide'], rows[0]['scale']) == ([3.0, 1.0], [1.5, 4.0], 3, [1, 1, 1])
    assert made_effects.falls_rows(dict(_zone(), floor=['ggggg'] * 5)) == []


def test_a_fall_block_with_no_drop_stops_the_maker_by_name():
    flat = dict(_zone(), heights=[[150] * 5 for _ in range(5)])
    with pytest.raises(ValueError, match='isle.*1, 1'):
        made_effects.falls_rows(flat)


def test_a_zone_s_fall_is_added_once_and_its_other_effects_stay(tmp_path):
    os.makedirs(tmp_path / 'zones')
    zone = dict(_zone(), effects=[dict(name='ef_env_torch', file='t.ptcl', at=[0, 0, 0], turn=0.0, scale=[1, 1, 1])])
    (tmp_path / 'zones' / 'isle.json').write_text(json.dumps(zone))
    for _ in range(2):
        made_effects.add_falls(str(tmp_path))
    got = json.loads((tmp_path / 'zones' / 'isle.json').read_text())
    assert [e['name'] for e in got['effects']] == ['ef_env_torch', made_effects.FALL]
    assert made_effects.named(str(tmp_path))[made_effects.FALL] == made_effects.FALL_FILE


def test_the_slope_under_a_fall_wears_the_zone_s_own_wall_rock():
    chosen = {'ground': 'grass', 'wall': 'rock', 'lid': 'top'}
    assert make_zone.wear_of(chosen, 'waterfall') == 'rock'
    assert [make_zone.wear_of(chosen, role) for role in ('wall', 'pit', 'path', 'shore', 'pier')] == ['rock', 'rock', 'grass', None, 'grass']
    assert not hasattr(made_ice, 'falls'), 'no blue of ours'


def test_the_made_fall_holds_every_emitter_of_let_s_go_s_file():
    """The sheets, the foam, the floating rings and the ripple: the maker keeps what the file has."""
    names = ['basecolor', 'center', 'waterfall', 'float_tubu', 'hamon']
    got = made_effects.effect_of(made_effects.FALL, [dict(name=n) for n in names], [dict(set='ef_env_cave_water')] * len(names))
    assert [e['name'] for e in got['emitters']] == names and all(e['set'] == 'ef_env_cave_water' for e in got['emitters'])


def _sheet(name):
    """A sheet of the cave fall as the file gives it: its top (y 38.8) reads the picture's row 0, its foot row 1."""
    pos = [[-5.3, 38.8, -13.9], [5.3, 38.8, -13.9], [-5.3, 0.0, 13.9], [5.3, 0.0, 13.9]]
    uv = [[0.07, 0.0], [0.96, 0.0], [0.07, 1.0], [0.96, 1.0]]
    return dict(name=name, slide=[[0.7, 1.0, 0.0, 0.002]], mesh=dict(pos=pos, uv=uv, tris=[0, 2, 1, 1, 2, 3], alpha=[1.0, 0.0, 1.0, 0.0]))


def test_let_s_go_s_sheets_lie_on_a_flat_face_over_the_fall_cells_and_nowhere_else():
    """Three cells wide, three long, a drop of 1.5: the face's corners are the block's, every point of it is inside the block, and the
    picture is repeated at the file's own size (0.106 cells across, 0.477 along the slope), never stretched."""
    records = [_sheet('basecolor'), _sheet('center'), dict(name='waterfall'), dict(name='float_tubu'), dict(name='hamon')]
    got = made_effects.sheets_over(records, 3, 1.5, 3)
    assert [(e['name'], e['slide']) for e in got] == [('basecolor', records[0]['slide']), ('center', records[1]['slide'])]
    mesh = got[0]['mesh']
    pos = [[c / 100 for c in p] for p in mesh['pos']]
    assert all(-1.5 - 1e-6 <= x <= 1.5 + 1e-6 and -1e-6 <= y <= 1.5 + 1e-6 and -1.5 - 1e-6 <= z <= 1.5 + 1e-6 for x, y, z in pos)
    corners = {(round(x, 3), round(y, 3), round(z, 3)) for x, y, z in pos}
    assert {(-1.5, 1.5, -1.5), (1.5, 1.5, -1.5), (-1.5, 0.0, 1.5), (1.5, 0.0, 1.5)} <= corners
    assert all(abs((y - 0.75) * 3 + z * 1.5) < 1e-4 for _, y, z in pos), 'a flat face, from the top line to the foot line'
    assert len(mesh['pos']) == 4 * 28 and len(mesh['tris']) == 6 * 28 and set(mesh['alpha']) == {1.0}
    assert {u for u, _ in mesh['uv']} == {0.07, 0.96}
    assert sorted({round(v, 3) for _, v in mesh['uv']}) == [0.0, round((1.5 ** 2 + 3 ** 2) ** 0.5 / (0.388 ** 2 + 0.2774 ** 2) ** 0.5, 3)]


def test_the_cave_fall_s_three_foot_emitters_stand_once_per_foot_cell():
    row = made_effects.falls_rows(_zone())[0]
    got = made_effects.foot_rows(row)
    assert [r['at'] for r in got] == [[1.5, 1.5, 4.0], [2.5, 1.5, 4.0], [3.5, 1.5, 4.0]]
    assert {(r['name'], r['file']) for r in got} == {(made_effects.FALL_FOOT, made_effects.FALL_FILE)}
    records = [_sheet('basecolor'), dict(name='waterfall'), dict(name='float_tubu'), dict(name='hamon')]
    assert [e['name'] for e in made_effects.foot_of(records)] == ['waterfall', 'float_tubu', 'hamon']
