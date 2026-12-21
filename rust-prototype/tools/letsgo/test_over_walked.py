"""BUG-2601b098 (low-props-cut, rules 0 and P of design/OVER-WALKED-CELLS-1221): a prop that stands over a cell FireRed walks is moved off it, cut by pieces
or taken whole; fence material held by a building part is cut as a fence is. Made-up maps of letters, no model, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_over_walked.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402

FLAT = lambda x, z: 0.0


def box_tris(x0, x1, z0, z1, y0, y1, name):
    t = [(name, ((x0, y1, z0), (x1, y1, z0), (x1, y1, z1))), (name, ((x0, y1, z0), (x1, y1, z1), (x0, y1, z1)))]
    for (ax, az), (bx, bz) in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
        t.append((name, ((ax, y0, az), (bx, y0, bz), (bx, y1, bz))))
        t.append((name, ((ax, y0, az), (bx, y1, bz), (ax, y1, az))))
    return t


def part_of(key, tris, kind):
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    bbox = (min(xs), max(xs), min(zs), max(zs))
    return dict(key=key, kind=kind, tris=tris, bbox=bbox, centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2),
                low=min(v[1] for _, t in tris for v in t))


def box(key, x0, x1, z0, z1, y1=0.9, y0=0.0, kind='prop', name='bench01'):
    return part_of(key, box_tris(x0, x1, z0, z1, y0, y1, name), kind)


def moved(part, res, key):
    """The part as the importer draws it once the rule's fit for `key` is applied."""
    f = res['moved'].get(key)
    return area_rules.moved_part(part, f) if f else part


def test_bench_moves_onto_blocked_row():
    fm = dict(tiles=['.....', 'XXXXX', '.....'])
    bench = box((0, 0), 1.05, 2.95, 0.15, 0.85)           # 1.9 x 0.7, 0.9 high; its middle is on the blocked row 1, its back 0.35 over the walked row 0
    assert area_rules.over_walked([bench], fm, FLAT), 'the bench names a cell as it stands'
    res = area_rules.over_walked_props([bench], fm, FLAT)
    f = res['moved'][(0, 0)]
    assert (f['dx'], f['dz']) == (0.0, 0.25) and not res['gone'] and not res['cut']
    assert area_rules.over_walked([moved(bench, res, (0, 0))], fm, FLAT) == {}, 'no cell is named once it is moved'


def test_bench_with_no_room_goes_whole():
    fm = dict(tiles=['.....', '..X..', '.....'])
    bench = box((0, 0), 0.7, 3.3, 0.65, 1.35)            # 2.6 long over one blocked cell: 0.8 over each walked one beside it
    res = area_rules.over_walked_props([bench], fm, FLAT)
    assert res['moved'] == {} and res['gone'] == {(0, 0)} and not res['cut']


def test_flower_bed_loses_one_shrub():
    fm = dict(tiles=['.........', '.XXXX....', '.........'])
    tris = []
    for i in range(1, 8):                                 # seven shrubs of one bed, a cell each, apart from each other (no corner shared); the bed is too long to move
        tris += box_tris(i - 0.45, i + 0.45, 0.55, 1.45, -0.05 if i == 2 else 0.0, 0.9, 'shrub')
    bed = part_of((0, 0), tris, 'prop')
    res = area_rules.over_walked_props([bed], fm, FLAT)
    assert res['moved'] == {} and res['gone'] == set()
    cut = res['cut']
    assert len(cut) == 30 and all(4.55 <= sum(v[0] for v in t) / 3 <= 7.45 for t in cut), 'the shrubs over the walked cells go'
    left = dict(bed, tris=[(n, t) for n, t in bed['tris'] if t not in cut])
    assert area_rules.over_walked([left], fm, FLAT) == {} and len(left['tris']) == 40, 'the four on the blocked cells stay, the one the bed stands by too'


def test_railing_goes_to_the_water_line():
    fm = dict(tiles=['..W', '..W', '.XW', '.XW', '..W', '..W'])
    rail = box((0, 0), 0.75, 1.05, 0.5, 4.5, y1=0.8, name='rail')    # a quay railing 0.3 thick on the walked cells, its middle on the blocked ones: the cull leaves it
    res = area_rules.over_walked_props([rail], fm, FLAT)
    f = res['moved'][(0, 0)]
    assert (f['dx'], f['dz']) == (0.5, 0.0), 'to the line between the walked cell and the water, the first shift that names nothing'
    assert area_rules.over_walked([moved(rail, res, (0, 0))], fm, FLAT) == {}
    # no ground is drawn anywhere it could stand: it would hang there, so it goes
    edge = lambda x, z: 0.0 if 0.6 < x < 1.0 else -0.5
    res = area_rules.over_walked_props([rail], fm, edge)
    assert res['moved'] == {} and res['gone'] == {(0, 0)}


def test_planter_may_lean_bench_may_not():
    fm = dict(tiles=['......', 'XXXXXX', '......'])
    bench = box((0, 0), 1.05, 2.95, 0.15, 0.85)           # as in the first test: its first way out is 0.25 south
    lean = box((9, 9), 2.8, 3.6, 1.0, 1.45, y1=1.4, kind='building', name='wall')       # a block on the blocked row: the bench's end would stand 1 sample on it
    res = area_rules.over_walked_props([bench, lean], fm, FLAT, keep={(9, 9)})
    assert (res['moved'][(0, 0)]['dx'], res['moved'][(0, 0)]['dz']) == (0.0, 0.25)
    inside = box((9, 9), 1.8, 3.6, 1.0, 1.45, y1=1.4, kind='building', name='wall')     # 5 samples of it: more than a row
    res = area_rules.over_walked_props([bench, inside], fm, FLAT, keep={(9, 9)})
    f = res['moved'].get((0, 0))
    assert f is None or (f['dx'], f['dz']) != (0.0, 0.25), 'a bench does not stand in a house'
    assert area_rules.PROP_OVERLAP == 4
    assert area_rules.overlap_rise({(0, 0), (1, 0), (2, 0), (3, 0)}, set(), {(3, 0), (5, 5)}) == 1


def test_fence_material_inside_a_gate_part_is_cut():
    fm = dict(tiles=['.....', '.....', '.....'])
    gate = part_of((0, 0), box_tris(0.2, 0.8, 0.2, 1.8, 0.0, 1.0, 'wall01') + box_tris(1.6, 3.4, 0.6, 1.4, 0.0, 0.9, 'roadfence01_com'), 'building')
    fences = area_rules.fence_material_parts([gate])
    assert len(fences) == 1 and fences[0]['kind'] == 'fence' and all(n == 'roadfence01_com' for n, _ in fences[0]['tris'])
    cut = area_rules.fence_cut(fences, fm, FLAT, others=[gate])
    assert sorted(cut) == sorted(t for n, t in gate['tris'] if n == 'roadfence01_com'), 'the fence triangles are returned, the wall none'
    assert area_rules.fence_material_parts([part_of((1, 1), box_tris(0, 1, 0, 1, 0, 1, 'wall01'), 'building')]) == []


def test_fence_cut_same_triangles():
    """fence_cut now reads its cells from over_walked: the cases of test_fence_cut.py (kept untouched) give what they gave."""
    fm = dict(tiles=['......', '.XX...', '......'])

    def rail(x0, x1, z, h=0.9):
        tris = []
        for zz in (z - 0.1, z + 0.1):
            tris += [('roadfence01_com', ((x0, 0.0, zz), (x1, 0.0, zz), (x1, h, zz))), ('roadfence01_com', ((x0, 0.0, zz), (x1, h, zz), (x0, h, zz)))]
        return dict(key=(0, 0), kind='fence', tris=tris, bbox=(x0, x1, z - 0.1, z + 0.1), centre=((x0 + x1) / 2, z))
    near, far = rail(0.6, 2.4, 1.0), rail(3.6, 5.4, 1.0)
    cells = area_rules.over_walked([far], fm, FLAT)
    assert sorted(cells) == [(4, 1), (5, 1)] and all(n >= 8 for by in cells.values() for n in by.values())
    assert area_rules.over_walked([near], fm, FLAT) == {}
    assert sorted(area_rules.fence_cut([near, far], fm, FLAT)) == sorted(t for _, t in far['tris'])


def test_the_importer_runs_rule_0_and_rule_p_on_the_scene_and_on_the_harbour_pier():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.fence_material_parts(others, md['cave'])" in src          # rule 0: fence_trim_of cuts the fence a building part holds
    assert "aparts = prop_fits(md, aparts, placed, fm, ground_final, log, mid, thing_dy, entry_cells, lift)" in src
    assert "culled = culled | md.get('over_gone', set())" in src                  # a prop with no place near goes with what the cull takes
    assert "kind in ('prop', 'sign') and area_rules.tri_key(c[0], c[1], c[2]) in prop_trim" in src
    assert "pier_props(mid, pier, root)" in src and "middle_cull=False" in src     # the pier file's props pass the same function (no cull passes it)
