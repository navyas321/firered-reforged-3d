"""kanto-steps: the one shared border the rule left is Pallet Town's with Route 1, both made by the released importer: route1's blocked border cell takes Pallet's height.
The ground behind the cell is within ROCK_SHELF of Pallet's, as the real border's is (Pallet stands at most 1.03 over it)."""
import json

import import_letsgo_field as field


def heights(rows):
    return dict(res=1, width=len(rows[0]), height=len(rows), grid=[list(r) for r in rows])


def test_route1_takes_pallets_height_on_the_blocked_border(tmp_path):
    fms = {'route1': dict(id='route1', tiles=['..', 'X.'], connections=[dict(map='pallet', direction='down', offset=0)]),
           'pallet': dict(id='pallet', tiles=['X.', '..'], connections=[])}
    (tmp_path / 'route1_height.json').write_text(json.dumps(heights([[1.0, 0.0], [1.0, 0.0]])))
    (tmp_path / 'pallet_height.json').write_text(json.dumps(heights([[2.03, 0.0], [0.0, 0.0]])))
    before = (tmp_path / 'pallet_height.json').read_bytes()
    field.released_shared_rock(str(tmp_path), fms, log=lambda *_: None)
    assert json.loads((tmp_path / 'route1_height.json').read_text())['grid'] == [[1.0, 0.0], [2.03, 0.0]]
    assert (tmp_path / 'pallet_height.json').read_bytes() == before, "the neighbour is not moved"
