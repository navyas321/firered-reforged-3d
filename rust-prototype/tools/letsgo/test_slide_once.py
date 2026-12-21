"""saffron-buildings (import clock 1.3.1): place_building judged a placed building against RED's body box (low-pieces-left: area_rules.placed_box_cells over every triangle of the
building) on EVERY call, and an entry's building is placed again and again (the bound's two placements, the single, each option, the join): the same building at the same place
was measured each time. It is measured once per placement in a map; the answer is the same."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402

FM = dict(tiles=['...', '...', '...'], behaviors=[])
FLAT = lambda x, z: 0.0
PART = dict(key=(0, 0), kind='building', bbox=(0.0, 1.0, 0.0, 1.0), tris=[('wall01', [(0.0, 0.1, 0.0), (1.0, 0.1, 0.0), (1.0, 1.0, 0.0)])])


def setup(monkeypatch):
    pl = dict(rec=dict(name='m'), door=dict(opening='down', node='d'), keep={(0, 0)}, src=(0.0, 0.0), dst=(1.0, 1.0), scale=1.0, cells=[], dy=0.0)
    monkeypatch.setattr(imp, '_place_building', lambda *a, **k: dict(pl))
    monkeypatch.setattr(imp, 'building_parts', lambda models, rec, door: [PART])
    calls = []
    real = area_rules.placed_box_cells
    monkeypatch.setattr(area_rules, 'placed_box_cells', lambda *a, **k: (calls.append(1), real(*a, **k))[1])
    return calls


def test_the_same_building_at_the_same_place_is_measured_against_the_body_box_once(monkeypatch):
    calls = setup(monkeypatch)
    entry = dict(at=(1, 1), kind='house', cells=[(1, 1)])
    first = imp.place_building({}, [], entry, FM, FLAT)
    n = len(calls)
    assert n >= 1, 'the made-up building is measured the first time'
    for _ in range(3):
        assert imp.place_building({}, [], entry, FM, FLAT) == first
    assert len(calls) == n, 'measured again for the same placement'


def test_another_map_or_another_place_is_measured_afresh(monkeypatch):
    calls = setup(monkeypatch)
    entry = dict(at=(1, 1), kind='house', cells=[(1, 1)])
    imp.place_building({}, [], entry, FM, FLAT)
    n = len(calls)
    imp.place_building({}, [], dict(entry, cells=[(1, 2)]), FM, FLAT)
    assert len(calls) > n, 'another entry cell'
    n = len(calls)
    imp.place_building({}, [], entry, dict(FM), FLAT)
    assert len(calls) > n, 'another map (the ground and the map are the memo\'s key)'
