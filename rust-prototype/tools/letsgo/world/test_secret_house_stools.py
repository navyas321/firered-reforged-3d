"""FireRed draws round yellow stools at (3,6) and (8,6) of the Safari Zone's secret house; it wore Bill's office chairs a cell lower."""
import json

from . import make_zone


def test_the_secret_house_s_seats_are_round_stools_where_firered_draws_them():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        rows = json.load(f)['furnished']['safari_secret_house']
    assert not [r for r in rows if r['part'].startswith('chair08')]
    assert sorted(r['cells'] for r in rows if r['part'] == 'chair05_01') == [[3, 6, 1, 1], [8, 6, 1, 1]]
