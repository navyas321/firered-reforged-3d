"""field-footprints.json (saffron-footprint-fit) against FireRed's own layout: every building the importer leaves on a map the file holds covers
no cell one walks on (world.json's tiles: not blocking, not water), but the door and warp cells it stands on. The file is the importer's own
record of where it put each building (import_letsgo_field.check_footprints: a real import stops by name when its buildings stand elsewhere),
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
        assert under(maps[mid], maps, rec) == [], (mid, under(maps[mid], maps, rec))


def test_saffron_the_rows_cells_are_clear_and_each_building_is_its_own():
    maps = register_areas.world()
    fm = maps['saffron']
    rec = doc()['maps']['saffron']
    covered = {tuple(c) for b in rec['buildings'] + rec['clusters'] for c in b['cells']}
    by_entry = {tuple(b['entry']): b for b in rec['buildings']}
    # #588's cells: (38, 12) and (43, 12) beside the gym's porch, (57, 27) in front of the Route 8 gate; each is a cell one walks on.
    for c in ((38, 12), (43, 12), (57, 27)):
        assert area_rules.walkable(fm, *c) and c not in covered, c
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
    near = [c for c in rec['hidden'][0]['cells'] if abs(c[0] - 33) <= 6 and abs(c[1] - 30) <= 6]
    assert near and any(area_rules.walkable(fm, *c) for c in rec['hidden'][0]['cells']), rec['hidden']
    assert tuple(silph['at']) in {tuple(b['entry']) for b in rec['buildings']}, 'a stand-in stands on the Silph Co. entry'
    # 0 walkable cells under any building the importer leaves on Saffron (the door and warp cells a building's face stands on excepted)
    assert under(fm, maps, rec) == []

