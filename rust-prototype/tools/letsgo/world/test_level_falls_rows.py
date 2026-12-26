"""The falls' effect rows on a fall out of the rock, and the maker's fall step over every kind of level fall."""
import json
import os

from world import made_effects
import added_cells
from test_added_cells import place, zone

FALL = 0x13


def rock_fall():
    rows = ['###', '###', '###', '...', '###']
    return added_cells.applied(place(['   '] * 5, {(x, z): FALL for x in range(3) for z in (1, 2, 3)}), zone(rows))


def test_a_fall_out_of_the_rock_tops_and_lands_on_its_own_edges():
    rows = made_effects.falls_rows(rock_fall())
    assert len(rows) == 1 and (rows[0]['top'][0], rows[0]['foot'][0]) == (round(1.5 + made_effects.LIFT, 4), made_effects.LIFT), rows


def test_the_fall_step_runs_to_its_end_over_a_lifted_fall_a_rock_fall_and_one_it_cannot_serve(tmp_path):
    fall = [(x, z) for x in (1, 2, 3) for z in (2, 3, 4)]
    lifted = added_cells.applied(place(['     '] * 7, {c: FALL for c in fall}), zone(['.....', '#~~~#', '#...#', '#...#', '#...#', '#~~~#', '.....']))
    round_ = added_cells.applied(place(['     '] * 7, {c: FALL for c in fall}), zone(['.....', '.~~~#', '....#', '....#', '....#', '.~~~#', '.....']))
    os.makedirs(tmp_path / 'zones')
    for name, z in (('lifted', lifted), ('rock', rock_fall()), ('round', round_)):
        (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(z, zone=name, effects=[])))
    said = []
    made_effects.add_falls(str(tmp_path), said.append)
    first = {f: (tmp_path / 'zones' / f).read_bytes() for f in os.listdir(tmp_path / 'zones')}
    made_effects.add_falls(str(tmp_path), said.append)
    assert first == {f: (tmp_path / 'zones' / f).read_bytes() for f in os.listdir(tmp_path / 'zones')}
    rows = {n: json.loads((tmp_path / 'zones' / (n + '.json')).read_text())['effects'] for n in ('lifted', 'rock', 'round')}
    assert all(len(rows[n]) == 1 and rows[n][0]['top'][0] > rows[n][0]['foot'][0] for n in ('lifted', 'rock')), rows
    assert rows['round'] == [] and len(set(said)) == 1 and 'round' in said[0]
    from test_made_falls import _sheet
    effects = {made_effects.FALL: dict(emitters=[_sheet('basecolor'), _sheet('center'), dict(name='waterfall'), dict(name='float_tubu'), dict(name='hamon')])}
    made_effects.falls_table(str(tmp_path), effects, None)
    assert list(effects) == [made_effects.FALL_FOOT]
