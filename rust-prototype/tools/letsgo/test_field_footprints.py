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
# even where its walls still cover cells one walks on. Saffron's Gym is the one such building left; its two cells are the known leftover
# (find saffron-gym-covers-two-walkable-cells), listed here so that any other cell under any building fails.
KNOWN = {'saffron': [([46.0, 12.0], [(38, 12), (43, 12)])]}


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
    # #588's cells: (57, 27) in front of the Route 8 gate is clear; (38, 12) and (43, 12) beside the gym's porch are still under the Gym's walls
    # (D-617, KNOWN above) and under no other building.
    assert area_rules.walkable(fm, 57, 27) and (57, 27) not in covered
    for c in ((38, 12), (43, 12)):
        assert area_rules.walkable(fm, *c) and [b['entry'] for b in rec['buildings'] + rec['clusters'] if list(c) in [list(x) for x in b['cells']]] == [[46.0, 12.0]], c
    # The gym stands on its own door with its own building, the dojo's parts not in it (the model's nodes: bldg_gym, bldg_kakutou).
    gym = by_entry[(46.0, 12.0)]
    assert (gym['model'], gym['door']) == ('town011_00', 'doorway_01_gym'), gym
    # The Route 8 gate's entry is an east arrow warp: its gate stands east of the warp cell, the cell one walks up by left open.
    gate = next(e for e in world_fit.entries(fm, maps) if e['map'] == 'route8_gate_west')
    assert gate['cells'] == [(58, 27)] and gate['arrow'] == 'right' and world_fit.entry_face(gate, 'left') == (58.5, 27)
    assert (58, 27) in by_entry and all(c[0] >= 58 for c in by_entry[(58.0, 27.0)]['cells']), by_entry.get((58, 27))


def test_silph_co_is_left_out_and_stood_in_and_no_building_of_saffron_stands_on_a_cell_one_walks_on():
    maps = register_areas.world()
    fm = maps['saffron']
    rec = doc()['maps']['saffron']
    silph = next(e for e in world_fit.entries(fm, maps) if e['map'] == 'silph_co_1f')
    assert silph['cells'] == [(33, 30)]
    # D-894 (rule of D-614): Silph Co.'s own model has no door node and no fit within the bound clears the walkable cells under it, so it is hidden whole;
    # the kit's stand-in building stands on its entry. Exactly one building is hidden on Saffron, and it is the one standing over Silph Co.'s entry.
    assert len(rec['hidden']) == 1, rec['hidden']
    # The hidden building is the model's own node of Silph Co. (the tree and the two shadows that touch it are parts of the same cluster and go with it).
    assert 'town011_00_obj/yamabuki_buil' in rec['hidden'][0]['nodes'], rec['hidden'][0]['nodes']
    assert any(area_rules.walkable(fm, *c) for c in rec['hidden'][0]['cells']), rec['hidden']
    assert tuple(silph['at']) in {tuple(b['entry']) for b in rec['buildings']}, 'a stand-in stands on the Silph Co. entry'
    # 0 walkable cells under any building the importer leaves on Saffron (the door and warp cells a building's face stands on excepted)
    assert under(fm, maps, rec) == KNOWN['saffron']



def test_check_footprints_passes_the_record_it_wrote_and_stops_by_name_on_a_different_hidden_building(tmp_path, monkeypatch):
    import import_letsgo_field as imp
    rec = doc()['maps']['saffron']
    path = tmp_path / 'f.json'
    path.write_text(json.dumps(dict(maps=dict(saffron=rec))), encoding='utf-8')
    monkeypatch.delenv('FR3D_WRITE_FIELD_FOOTPRINTS', raising=False)
    imp.check_footprints('saffron', rec, log=lambda *a: None, path=str(path))
    assert imp.check_footprints('saffron', rec, log=lambda *a: None, path=str(path)) is None
    other = dict(rec, hidden=[])
    lines = []
    differs = imp.check_footprints('saffron', other, log=lines.append, path=str(path))
    assert differs == ['hidden[0]'], differs
    assert any('REPORT' in l and 'hidden[0]' in l for l in lines), lines
