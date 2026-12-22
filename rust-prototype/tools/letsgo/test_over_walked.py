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


# ---- rules F and B (OVER-WALKED-CELLS-1221 sections 2) ----

def ring_tris(cx, cz, r, h, name='rim01', n=32):
    import math
    tris = []
    for i in range(n):
        a, b = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        ax, az, bx, bz = cx + r * math.cos(a), cz + r * math.sin(a), cx + r * math.cos(b), cz + r * math.sin(b)
        tris.append((name, ((ax, 0.0, az), (bx, 0.0, bz), (bx, h, bz))))
        tris.append((name, ((ax, 0.0, az), (bx, h, bz), (ax, h, az))))
        ia, ib = (cx + (r - 0.3) * math.cos(a), cz + (r - 0.3) * math.sin(a)), (cx + (r - 0.3) * math.cos(b), cz + (r - 0.3) * math.sin(b))
        tris.append((name, ((ax, h, az), (bx, h, bz), (ib[0], h, ib[1]))))      # the rim's top, 0.3 wide
        tris.append((name, ((ax, h, az), (ib[0], h, ib[1]), (ia[0], h, ia[1]))))
    return tris


def test_fountain_takes_its_block():
    tiles = ['.........'] * 8
    tiles[3] = '...XXX...'
    tiles[4] = '...XXX...'
    fm = dict(tiles=tiles)
    rim = part_of((0, 0), ring_tris(4.1, 3.45, 1.7, 0.65), 'prop')       # a round rim 3.4 across over a block of 3 x 2 cells
    assert area_rules.over_walked([rim], fm, FLAT), 'the rim names cells as it stands'
    f = area_rules.block_fit([rim], fm, FLAT)
    assert f is not None and abs(f['kx'] - 3.0 / 3.4) < 0.01 and abs(f['kz'] - 2.0 / 3.4) < 0.01
    after = area_rules.moved_part(rim, f)
    assert abs((after['bbox'][1] - after['bbox'][0]) - 3.0) < 0.02 and abs((after['bbox'][3] - after['bbox'][2]) - 2.0) < 0.02
    assert abs(after['centre'][0] - 4.0) < 0.02 and abs(after['centre'][1] - 3.5) < 0.02
    assert area_rules.over_walked([after], fm, FLAT) == {}
    tiles[4] = '.........'                                                   # a block of 3 x 1: 0.29 across is under the bound, the piece is rule P's
    assert area_rules.block_fit([rim], dict(tiles=tiles), FLAT) is None


def test_a_fitted_block_stands_whole_so_no_stone_stands_in_the_basin():
    tiles = ['.........'] * 8
    tiles[3] = '...XXX...'
    tiles[4] = '...XXX...'
    fm = dict(tiles=tiles)
    rim = part_of((0, 0), ring_tris(4.1, 3.45, 1.7, 0.65), 'prop')
    f = area_rules.block_fit([rim], fm, FLAT)
    assert f['group'] == [(3, 3), (3, 4), (4, 3), (4, 4), (5, 3), (5, 4)], f['group']
    cover = [[0.0] * 9 for _ in range(8)]
    cover[3][3] = 0.2                                                   # the oval's corner cell: under half covered, a stone would stand on it
    md = dict(block_cells=list(f['group']))
    area_rules.block_cover([md, dict()], cover)
    assert all(cover[z][x] == 1.0 for x, z in f['group']), cover
    assert cover[3][2] == 0.0 and cover[2][3] == 0.0, 'the cells beside the block stay as they were'
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.block_cover(md_list, heights['cover'])" in src and "md.setdefault('block_cells', []).extend(bf['group'])" in src


def gate_fixture():
    """A gate house on a block of 6 x 4 cells (x 3..8, z 1..4; its faces at x 2.5, 8.5, z 0.5, 4.5), its door in the west face."""
    tiles = ['..............'] * 6
    for z in range(1, 5):
        tiles[z] = '...XXXXXX.....'
    return dict(tiles=tiles)


def test_gate_porch_goes_gate_stays():
    fm = gate_fixture()
    walls = box((0, 0), 2.5, 8.5, 0.5, 4.5, y1=3.0, kind='building', name='wall01')
    door = box((0, 1), 2.45, 2.5, 2.3, 2.7, y1=1.0, kind='building', name='door01')
    porch = box((0, 2), 1.24, 2.45, 0.7, 4.3, y1=1.0, kind='building', name='porch01')       # 1.26 wide, 3.6 across: over the entry and the cells each side
    parts = [walls, door, porch]
    assert area_rules.over_walked(parts, fm, FLAT), 'the porch names the cells before 2.5'
    res = area_rules.building_over_walked(parts, fm, FLAT, free={(2, 2), (2, 3)}, out=(-1, 0), beyond=lambda p: p['key'] == (0, 2))
    assert res['off'] == {(0, 2)} and res['slide'] is None and res['left'] == []


def test_house_slides_into_its_block():
    tiles = ['.......'] * 6
    for z in range(1, 4):
        tiles[z] = '..XXXX.'
    fm = dict(tiles=tiles)                                                   # block x 2..5, z 1..3: its south face at z 3.5
    body = box((0, 0), 1.5, 5.5, 0.6, 3.5, y1=3.0, kind='building', name='wall01')
    plinth = box((0, 1), 1.6, 5.4, 3.5, 3.8, y1=0.5, kind='building', name='step01')       # 0.3 past the face, over the row in front
    res = area_rules.building_over_walked([body, plinth], fm, FLAT, free=(), out=(0, 1), beyond=lambda p: False)
    assert res['off'] == set() and res['slide'] == (0.0, -0.25) and res['left'] == []


def test_building_never_cut_or_hidden():
    tiles = ['.......'] * 7
    for z in range(1, 4):
        tiles[z] = '..XXXX.'
    fm = dict(tiles=tiles)
    body = box((0, 0), 1.5, 5.5, 0.6, 4.7, y1=1.2, kind='building', name='wall01')           # 1.2 cells past the block: no slide of half a cell clears it
    res = area_rules.building_over_walked([body], fm, FLAT, free=(), out=(0, 1), beyond=lambda p: False)
    assert res['off'] == set() and res['slide'] is None and res['left'], 'nothing is taken, the cells it keeps are reported'


def test_the_importer_runs_rule_f_in_the_footprint_fit_and_rule_b_before_a_building_is_made():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert "area_rules.block_fit(cluster, fm, ground_final, free, lift)" in src
    assert "pl = over_walked_building(pl, rec, d, e, fm, ground_final, jp, models, mid, log)" in src
    assert "area_rules.building_over_walked(placed, fm, ground_final, free, OUTWARD[d['opening']]" in src
    assert "aparts = footprint_fits(md, aparts, placed, fm, ground, log, mid, footprints, entry_cells, ground_final, lift)" in src


def test_a_slide_that_takes_the_door_off_its_entry_is_not_made():
    """Coordinator's question on rule B: the door, its leaf and frame are parts of the building and move with it; the warp stays on the entry cell. So a slide may not
    take the door's middle off its warp cell along the wall by more than the door fit (import_letsgo_field.DOOR_OFF, 0.1): `allow` refuses it."""
    tiles = ['.......'] * 6
    for z in range(1, 4):
        tiles[z] = '..XXXX.'
    fm = dict(tiles=tiles)
    body = box((0, 0), 1.5, 5.5, 0.6, 3.5, y1=3.0, kind='building', name='wall01')
    plinth = box((0, 1), 1.6, 5.4, 3.5, 3.8, y1=0.5, kind='building', name='step01')
    # the way in is a quarter along the wall: only a slide across the door clears it, and that takes the door off its warp
    shifted = box((0, 1), 1.6, 5.4, 3.5, 3.8, y1=0.5, kind='building', name='step01')
    refuse_across = lambda s: s[0] == 0.0
    res = area_rules.building_over_walked([body, plinth], fm, FLAT, free=(), out=(0, 1), beyond=lambda p: False, allow=refuse_across)
    assert res['slide'] == (0.0, -0.25), 'along the door axis the door stays on its entry cell'
    res = area_rules.building_over_walked([body, plinth], fm, FLAT, free=(), out=(0, 1), beyond=lambda p: False, allow=lambda s: False)
    assert res['slide'] is None and res['left'], 'a refused slide leaves the building and reports it'
    assert shifted


def test_door_stays_on_its_warp_cell_helper():
    import import_letsgo_field as f
    pl = dict(src=(4.0, 3.5), dst=(4.0, 3.5), scale=1.0)
    d = dict(centre=(4.0, 3.5), opening='down')
    e = dict(at=(4, 4))
    assert f.door_stays(pl, d, e, (0.0, -0.25)) is True      # along the door axis: still on the warp's column
    assert f.door_stays(pl, d, e, (0.25, 0.0)) is False      # 0.25 across: off the warp by more than DOOR_OFF
    assert f.door_stays(pl, d, e, (0.05, -0.5)) is True


def test_a_large_prop_is_cut_in_whole_pieces_never_through_a_piece():
    # the wedge (BUG-ff9383fb): rule P step 2 of a made-up large prop (a long quay-side stack of crates, one joined piece each) over walked cells:
    # every piece that is left is whole (all of its faces), every piece cut is whole too: no face is torn out of a piece at the prop's rim
    fm = dict(tiles=['..........', '.XXXXXXXX.', '..........'])
    tris = []
    for i in range(1, 9):
        tris += box_tris(i - 0.48, i + 0.48, 0.52, 1.48, 0.0, 0.9, 'crate')
    tris += box_tris(8.5, 10.4, 0.52, 1.48, 0.0, 0.9, 'crate')      # the last crate hangs 1 cell over the walked end
    prop = part_of((0, 0), tris, 'prop')
    res = area_rules.over_walked_props([prop], fm, FLAT)
    cut = res['cut']
    assert cut and not res['gone'], 'the crate over the walked end is cut, the rest stays'
    groups = area_rules._vertex_groups([t for _, t in prop['tris']])
    cut_set = set(cut)
    for g in set(groups):
        faces = [t for (n, t), k in zip(prop['tris'], groups) if k == g]
        n_cut = sum(1 for t in faces if t in cut_set)
        assert n_cut in (0, len(faces)), 'a piece is cut whole or not at all: %d of %d faces' % (n_cut, len(faces))
    if cut:
        left = dict(prop, tris=[(n, t) for n, t in prop['tris'] if t not in cut_set])
        assert area_rules.over_walked([left], fm, FLAT) == {}, 'what is left names no cell'
        assert len(left['tris']) >= 10 * 8, 'the crates on the blocked cells stay whole'


def test_a_prop_whose_faces_are_a_hair_apart_is_still_one_piece():
    # a weld an exporter left open (each face's corners 2 mm off its neighbour's): one piece to the eye, so one piece to the cut: a row of crates
    # of such faces is cut crate by crate, never through a crate (a torn rim over the walked cells)
    fm = dict(tiles=['..........', '.XXXXXXXX.', '..........'])
    tris = []
    for i in range(1, 9):
        tris += box_tris(i - 0.48, i + 0.48, 0.52, 1.48, 0.0, 0.9, 'crate')
    tris += box_tris(8.5, 10.4, 0.52, 1.48, 0.0, 0.9, 'crate')
    tris = [(n, tuple((v[0] + 0.002 * (k % 3 - 1), v[1] + 0.002 * (k % 2), v[2] + 0.002 * (k % 5 - 2)) for v in t)) for k, (n, t) in enumerate(tris)]
    prop = part_of((0, 0), tris, 'prop')
    res = area_rules.over_walked_props([prop], fm, FLAT)
    cut_set = set(res['cut'])
    crates = [set(range(c * 10, c * 10 + 10)) for c in range(9)]
    for c in crates:
        n_cut = sum(1 for k in c if prop['tris'][k][1] in cut_set)
        assert n_cut in (0, 10), 'a crate is cut whole or not at all: %d of 10 faces' % n_cut
    assert cut_set and len(cut_set) == 10, 'the crate over the walked end goes, no other face'


def test_a_planter_is_never_moved_across_a_fence():
    # Cerulean (38,26): FireRed's fence runs along the blocked column; Let's Go's planter stood beside it on the walked cell and was moved west until it stood
    # astride the fence.
    fm = dict(tiles=['.X.', '.X.', '.X.'], cells=[1, 0xf5, 1] * 3, fence_metatiles=[0xf5])
    planter = box((0, 0), 1.3, 2.2, 0.3, 1.7, name='plant01')
    res = area_rules.over_walked_props([planter], fm, FLAT)
    if (0, 0) not in res['gone']:
        q = moved(planter, res, (0, 0))
        xs = [v[0] for _, tri in q['tris'] for v in tri]
        assert not (min(xs) < 1.0 < max(xs)), (min(xs), max(xs))


def test_a_fountains_basin_and_its_water_take_the_block_by_themselves():
    """BUG-079e801d: Celadon's benches stand round the basin in the model; fitted as one with them the basin shrank to a ring on two stones, and its water was left behind."""
    tiles = ['.........'] * 8
    tiles[3] = '...XXX...'
    tiles[4] = '...XXX...'
    fm = dict(tiles=tiles)
    basin = part_of((0, 0), ring_tris(4.1, 4.2, 1.7, 0.65, name='fountain01_area06'), 'prop')
    water = part_of((1, 0), box_tris(2.8, 5.4, 2.9, 5.5, 0.29, 0.3, 'sea_com'), 'water')
    bench = box((2, 0), 2.0, 6.2, 3.8, 5.8, name='roadbench02_area07')
    fit, taken, was = area_rules.fountain_fit([basin, bench], [basin, water, bench], fm)
    assert [p['key'] for p in taken] == [(0, 0), (1, 0)], 'the bench stays where it is'
    after = area_rules.moved_part(basin, fit)['bbox']
    assert [round(v, 2) for v in after] == [2.5, 5.5, 2.5, 4.5], after
    wet = area_rules.moved_part(water, fit)['bbox']
    assert wet[0] >= after[0] and wet[1] <= after[1] and wet[2] >= after[2] and wet[3] <= after[3], wet
    assert [round(v, 1) for v in was] == [2.4, 5.8, 2.5, 5.9]
    assert area_rules.fountain_fit([bench], [bench], fm) is None, 'no basin, no fit'
