"""field-footprints.json (saffron-footprint-fit) against FireRed's own layout: every building the importer leaves on a map the file holds covers
no cell one walks on (world.json's tiles: not blocking, not water), but the door and warp cells it stands on. The file is the importer's own
record of where it put each building (import_letsgo_field.check_footprints: a real import reports by name (D-966) when its buildings stand elsewhere),
so this test reads FireRed's layout against what the importer fits. No Let's Go files needed: world.json is the game's made data."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import area_rules  # noqa: E402
import register_areas  # noqa: E402
import world_fit  # noqa: E402

FOOTPRINTS = os.path.join(HERE, 'field-footprints.json')


def doc():
    with open(FOOTPRINTS, encoding='utf-8') as f:
        return json.load(f)


def free_cells(fm, maps):
    """The cells a building's face may stand on (import_letsgo_field: an entry's own cells, and any door or warp cell, DOOR_BEHAVIOURS)."""
    w = len(fm['tiles'][0])
    free = {tuple(c) for e in world_fit.entries(fm, maps) for c in e['cells']}
    free |= {(i % w, i // w) for i, b in enumerate(fm.get('behaviors') or []) if b in area_rules.DOOR_BEHAVIOURS}
    return free


# D-617 (the owner: a missing building is worse than eaves over a path): a building at an entry that has a door keeps its best pinned fit
# even where its walls still cover cells one walks on. Since BUG-268a6413 Saffron's Gym is its own node (bldg_gym) and the Fighting Dojo
# (bldg_kakutou) its own; the Dojo fits at its entry at no scale (its porch roof, 1.9 up, over (40, 13)), so by D-1125 it stays with the Gym,
# as in 0.20.5, and the Gym's building covers (38, 12) under the Dojo's walls (0.20.5: (38, 12) and (43, 12)); BUG-268a6413 stays open for it.
# Listed here so that any other cell under any building fails.
KNOWN = {'saffron': [([46.0, 12.0], [(38, 12)])]}


def under(fm, maps, rec):
    """Each building of a map's record with the cells one walks on it covers."""
    free = free_cells(fm, maps)
    out = []
    for b in rec['buildings'] + rec['clusters']:
        bad = [tuple(c) for c in b['cells'] if tuple(c) not in free and area_rules.walkable(fm, *c)]
        if bad:
            out.append((b.get('entry') or b.get('nodes'), bad))
    return out


def test_no_building_of_a_map_the_file_holds_covers_a_cell_one_walks_on():
    maps = register_areas.world()
    held = doc()['maps']
    assert 'saffron' in held, 'the file holds Saffron (saffron-footprint-fit)'
    for mid, rec in held.items():
        assert rec['buildings'], f'{mid}: no building on an entry'
        assert under(maps[mid], maps, rec) == KNOWN.get(mid, []), (mid, under(maps[mid], maps, rec))


def test_saffron_the_rows_cells_are_clear_and_each_building_is_its_own():
    maps = register_areas.world()
    fm = maps['saffron']
    rec = doc()['maps']['saffron']
    covered = {tuple(c) for b in rec['buildings'] + rec['clusters'] for c in b['cells']}
    by_entry = {tuple(b['entry']): b for b in rec['buildings']}
    # #588's cells: (57, 27) in front of the Route 8 gate is clear; (43, 12) beside the gym's porch is clear since the Gym is the parts under its
    # own node (BUG-268a6413); (38, 12) is under the Fighting Dojo's walls, which stay with the Gym's building (D-1125, KNOWN).
    assert area_rules.walkable(fm, 57, 27) and (57, 27) not in covered
    assert area_rules.walkable(fm, 43, 12) and (43, 12) not in covered
    # The gym stands on its own door with its own building and the Dojo's (the model's nodes: bldg_gym, bldg_kakutou); the Dojo's entry has no
    # building of its own in the record: the Gym's draws it.
    gym = by_entry[(46.0, 12.0)]
    assert (gym['model'], gym['door']) == ('town011_00', 'doorway_01_gym'), gym
    assert (40.0, 12.0) not in by_entry, by_entry.get((40.0, 12.0))
    # The Route 8 gate's entry is an east arrow warp: its gate stands east of the warp cell, the cell one walks up by left open.
    gate = next(e for e in world_fit.entries(fm, maps) if e['map'] == 'route8_gate_west')
    assert gate['cells'] == [(58, 27)] and gate['arrow'] == 'right' and world_fit.entry_face(gate, 'left') == (58.5, 27)
    assert (58, 27) in by_entry and all(c[0] >= 58 for c in by_entry[(58.0, 27.0)]['cells']), by_entry.get((58, 27))


def test_silph_co_is_its_own_building_and_no_building_of_saffron_stands_on_a_cell_one_walks_on():
    maps = register_areas.world()
    fm = maps['saffron']
    rec = doc()['maps']['saffron']
    silph = next(e for e in world_fit.entries(fm, maps) if e['map'] == 'silph_co_1f')
    assert silph['cells'] == [(33, 30)]
    # D-894 (rule of D-614) stood Silph Co. in: its own model has no door node. BUG-268a6413: its door is the one Let's Go sets with no doorway
    # (town011_door02, instance_doors), so its own building (town011_00_obj/yamabuki_buil) stands at its entry by that door; no other piece
    # of the record is Silph Co.'s and none is hidden.
    by_entry = {tuple(b['entry']): b for b in rec['buildings']}
    assert (by_entry[tuple(silph['at'])]['model'], by_entry[tuple(silph['at'])]['door']) == ('town011_00', 'town011_door02'), by_entry.get(tuple(silph['at']))
    assert not rec['hidden'], rec['hidden']
    assert not any('yamabuki' in n for b in rec['clusters'] for n in b['nodes']), rec['clusters']
    # 0 walkable cells under any building the importer leaves on Saffron (the door and warp cells a building's face stands on excepted)
    assert under(fm, maps, rec) == KNOWN['saffron']


def test_check_footprints_passes_the_record_it_wrote_and_reports_by_name_a_different_hidden_building(tmp_path, monkeypatch):
    import import_letsgo_field as imp
    rec = doc()['maps']['saffron']
    path = tmp_path / 'f.json'
    path.write_text(json.dumps(dict(maps=dict(saffron=rec))), encoding='utf-8')
    monkeypatch.delenv('FR3D_WRITE_FIELD_FOOTPRINTS', raising=False)
    imp.check_footprints('saffron', rec, log=lambda *a: None, path=str(path))
    assert imp.check_footprints('saffron', rec, log=lambda *a: None, path=str(path)) is None
    other = dict(rec, hidden=[rec['clusters'][0]])
    lines = []
    differs = imp.check_footprints('saffron', other, log=lines.append, path=str(path))
    assert differs == ['hidden[0]'], differs
    assert any('REPORT' in l and 'hidden[0]' in l for l in lines), lines
