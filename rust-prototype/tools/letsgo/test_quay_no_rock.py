"""R6, rock on the jetty (BUG-3c128194): Vermilion's (22,35) and (24,35) are a quay's end by the water. No low fence fits them, and they took a low
ROCK of the map: a yellow lump on the planks. A quay's fence cell takes no rock; with no low fence it takes the fence of the fence cell beside it."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import register_areas  # noqa: E402

FM = register_areas.world()['vermilion']
CELLS = ((22, 35), (24, 35))


def thing(kind):
    return dict(kind=kind, centre=[5.0, 5.0], parts=[dict(key=(1, 0), tris=[('m', [(5.0, 0.1, 5.0), (5.1, 0.3, 5.0), (5.0, 0.1, 5.1)])])])


def lows(monkeypatch, *kinds, fm=FM):
    monkeypatch.setattr(area_rules, 'low_pool', lambda a, b: [('town006_00', thing(k)) for k in kinds])
    monkeypatch.setattr(area_rules, '_inside_cell', lambda t: 1.0)
    monkeypatch.setattr(area_rules, '_thing_high', lambda t, k: 0.3)
    monkeypatch.setattr(area_rules, 'blocks_walk', lambda *a: False)
    monkeypatch.setattr(area_rules, 'fill_cut', lambda t: {})
    return area_rules.LowFills(fm, {}, {}, lambda x, z: 0.0)


def fills():
    rail = dict(model='road006_00', group=40, first=864, at=[19.25, 30.25], parts=[[40, 864]], low=0.0)
    return ([dict(cell=list(c), kind='fence', source=None) for c in CELLS]
            + [dict(cell=[x, 36], kind='fence', scale=1.0, mound_fallback=True, source=dict(rail)) for x in (22, 24)])


def test_the_quays_end_takes_the_rail_beside_it_not_a_rock(monkeypatch):
    f = fills()
    took = imp.give_low_things(f, lows(monkeypatch, 'rock'), lambda g: g['source'] is None)
    assert took == set(CELLS)
    for g, x in zip(f, (22, 24)):
        assert g['source']['model'] == 'road006_00' and g['cell'] == [x, 35] and g['kind'] == 'fence' and g['low'] and g['was'] == 'nosource', g


def test_a_low_fence_that_fits_is_taken_and_elsewhere_a_rock_still_is(monkeypatch):
    assert lows(monkeypatch, 'rock', 'fence').pick(22, 35, 'fence')['source']['model'] == 'town006_00'
    assert lows(monkeypatch, 'rock').pick(22, 35, 'fence') is None
    assert lows(monkeypatch, 'rock', fm=dict(FM, id='viridian', map_type='MAP_TYPE_ROUTE', tiles=[r.replace('W', '.') for r in FM['tiles']])).pick(22, 35, 'fence') is not None
