"""tree-fit-gate (BUG-f7011e49 cause B): SF-15's tree fit and its crown cut ran only on the maps that take the `north` rules; Pewter, Route 2, Route 3,
Route 22, Viridian and Cerulean never had it. It now runs on every map this importer makes that is not a cave; the footprint fit keeps `north`.
Made-up maps, no game files."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as ilf  # noqa: E402

ROW = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'trees-fit-on-every-map-not-only-north-ones.json')


def test_the_tree_fit_runs_on_a_map_that_is_not_a_cave_and_the_footprint_fit_keeps_the_north_flag():
    assert ilf.wants_tree_fits(False, False), 'a map without `north` is fitted'
    assert ilf.wants_tree_fits(False, True)
    assert not ilf.wants_tree_fits(True, False) and not ilf.wants_tree_fits(True, True), 'a cave is not'
    assert ilf.wants_footprint_fits(False, True)
    assert not ilf.wants_footprint_fits(False, False), 'the footprint fit keeps its `north` guard'
    assert not ilf.wants_footprint_fits(True, True)


def test_a_scene_without_the_north_flag_gets_its_trees_fitted_and_not_its_buildings(monkeypatch):
    calls = []
    monkeypatch.setattr(ilf, 'footprint_fits', lambda md, aparts, *a, **k: calls.append('footprint') or aparts)
    monkeypatch.setattr(ilf, 'tree_fits', lambda md, aparts, *a, **k: calls.append('trees') or aparts)

    def run(cave, north):
        calls.clear()
        md = dict(cave=cave)
        ilf.scene_fits(md, [], set(), {}, None, None, print, 'm', None, [], None, north)
        return list(calls), ('trim' in md)
    assert run(False, False) == (['trees'], True)
    assert run(False, True) == (['footprint', 'trees'], True), 'north maps: both, buildings first, as before'
    assert run(True, True) == ([], False) and run(True, False) == ([], False), 'a cave: neither'


def test_the_setup_row_names_exactly_the_maps_the_gate_newly_reaches():
    rows = ilf.plan()
    reached = ilf.tree_fit_maps(ilf.MAPS, rows)
    assert reached, 'the gate reaches maps the north flag left out (Pewter, Route 2, Route 3, Route 22 ...)'
    assert all(not ilf.MAPS[m].get('north') and not ilf.MAPS[m].get('released') for m in reached)
    assert not any(r['cave'] for m in reached for r in rows[m]), 'no cave'
    assert os.path.exists(ROW), 'the row of 1.2.0 is missing'
    row = json.load(open(ROW, encoding='utf-8'))
    assert row['at'] == '1.2.0'
    assert row['areas'] == reached, 'the row names the maps the rule reaches, not a typed list'
