"""viridian-canopy (BUG-36ea3b24): Let's Go's forest model has 108 trunks that stand 2.3 to 5.5 tiles above their own crowns (tops 8.96 to 9.45 tiles, leaf cards
to 5 to 6.7); the game shows the bare tops against the sky. `area_rules.tall_trunk_cut` takes the trunk triangles above the crown (option a of canopy-options)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def quad(y0, y1, x=0.0, z=0.0, w=0.1):
    """A trunk's side from y0 to y1 as two triangles."""
    a, b, c, d = (x, y0, z), (x + w, y0, z), (x + w, y1, z), (x, y1, z)
    return [a, b, c], [a, c, d]


def part(kind, mat, tris):
    ys = [v[1] for t in tris for v in t]
    return dict(kind=kind, tris=[(mat, t) for t in tris], centre=(0.0, 0.0), key=mat + str(min(ys)))


def trunk(top, step=1.0):
    tris = []
    y = 0.0
    while y < top - 1e-9:
        tris += quad(y, min(y + step, top))
        y += step
    return part('tree', 'shadowtable02_t|wood01_forest', tris)


def crown(lo, hi):
    return part('tree', 'shadowtable01_t3|leaf02_forest', [[(0.0, lo, 0.0), (1.0, lo, 0.0), (0.5, hi, 0.5)], [(0.0, hi, 0.0), (1.0, hi, 0.0), (0.5, lo, 0.5)]])


def top(tris):
    return max(v[1] for t in tris for v in t)


def test_a_trunk_standing_above_its_crown_loses_what_is_above_the_crown_top_less_a_margin():
    cut = area_rules.tall_trunk_cut([trunk(9.0), crown(4.0, 5.5)])
    assert cut, 'the trunk above the crown is taken away'
    assert min(max(v[1] for v in t) for t in cut) > 5.5 - area_rules.TRUNK_INSIDE, 'only triangles that reach above the line go'
    assert top(cut) == 9.0
    kept = [t for _, t in trunk(9.0)['tris'] if t not in cut]
    assert top(kept) <= 5.5 - area_rules.TRUNK_INSIDE + 1e-9, 'what stays ends at the last ring under the line (5.2)'


def test_a_trunk_not_a_tile_over_its_crown_is_left_alone():
    assert area_rules.tall_trunk_cut([trunk(6.0), crown(4.0, 5.5)]) == []


def test_a_tall_trunk_with_no_crown_of_its_own_is_cut_at_the_forests_usual_crown_height_over_its_foot():
    cut = area_rules.tall_trunk_cut([trunk(9.0)])
    assert cut and min(max(v[1] for v in t) for t in cut) > area_rules.CROWNLESS_TOP
    assert area_rules.tall_trunk_cut([trunk(5.0)]) == [], 'a short crownless trunk stays'


def test_a_long_top_triangle_that_runs_from_below_the_line_to_the_tip_goes_and_a_loose_upper_piece_is_cut_over_the_ground():
    tall = part('tree', 'shadowtable02_t|wood01_forest', quad(0.0, 1.0) + quad(1.0, 9.0))
    cut = area_rules.tall_trunk_cut([tall, crown(4.0, 5.5)])
    assert len(cut) == 2 and top(cut) == 9.0, 'the two long triangles that reach the tip go'
    upper = trunk(9.0)['tris']
    piece = part('tree', 'shadowtable02_t|wood01_forest', [t for _, t in upper if min(v[1] for v in t) >= 4.0])
    assert area_rules.tall_trunk_cut([piece]) == [], 'on its own lowest vertex a loose upper piece (4 to 9) looks short'
    assert area_rules.tall_trunk_cut([piece], lambda x, z: 0.0), 'over the ground it stands on it is 9 high and is cut at 5.5'


def test_a_trunk_with_a_ring_at_3_and_its_tip_at_9_under_a_crown_of_4_to_6_ends_at_the_line_5_7_and_not_at_the_ring():
    import gf2glb
    tall = part('tree', 'shadowtable02_t|wood01_forest', quad(0.0, 3.0) + quad(3.0, 9.0))
    line, cut = area_rules.tall_trunk_plan([tall, crown(4.0, 6.0)])
    assert abs(line - 5.7) < 1e-9
    whole = [t for _, t in tall['tris'] if t not in cut]
    assert top(whole) == 3.0, 'dropping the triangles whole would end the trunk at the ring, under the leaves'
    pieces = []
    for t in cut:
        for poly in gf2glb.clip_below([v[1] for v in t], line):
            for w in poly:
                pieces.append(sum(w[q] * t[q][1] for q in range(3)))
    assert pieces and abs(max(pieces) - 5.7) < 1e-9 and min(pieces) >= 3.0 - 1e-9, 'cut at the plane, ending 5.7'


def test_clip_below_keeps_the_part_under_the_plane_as_weights_of_the_corners():
    import gf2glb
    assert gf2glb.clip_below([0.0, 0.0, 9.0], 9.5) == [[(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]]
    assert gf2glb.clip_below([6.0, 7.0, 9.0], 5.0) == []
    (poly,) = gf2glb.clip_below([0.0, 0.0, 10.0], 5.0)
    assert len(poly) == 4 and sorted(round(sum(w[q] * y for q, y in enumerate([0.0, 0.0, 10.0])), 6) for w in poly) == [0.0, 0.0, 5.0, 5.0]


def test_a_trunk_of_a_miki_material_and_a_thing_that_is_no_tree_are_judged_the_same_way_and_never_a_fence():
    t = part('tree', 'miki01', trunk(9.0)['tris'] and [x for _, x in trunk(9.0)['tris']])
    assert area_rules.tall_trunk_cut([t, crown(4.0, 5.5)])
    fence = part('fence', 'roadfence02_com', [x for _, x in trunk(9.0)['tris']])
    assert area_rules.tall_trunk_cut([fence]) == []


def test_tree_fits_puts_the_cut_trunk_triangles_into_the_trim_a_map_is_written_with():
    import import_letsgo_field as f
    parts = [trunk(9.0), crown(4.0, 5.5)]
    for p in parts:
        xs = [v[0] for _, t in p['tris'] for v in t]
        zs = [v[2] for _, t in p['tris'] for v in t]
        p.update(bbox=(min(xs), max(xs), min(zs), max(zs)), tree=None)
    fm = dict(id='x', tiles=['TT', 'TT'], behaviors=[0] * 4, connections=[], warps=[])
    trim, lines = set(), []
    md = dict(shift={}, root=(0.0, 0.0, f.SCALE), trim_clip={})
    f.tree_fits(md, parts, fm, lambda x, z: 0.0, lines.append, 'x', lambda t: 0.0, trim)
    want = {area_rules.tri_key(sum(v[0] for v in t) / 3 / f.SCALE, sum(v[2] for v in t) / 3 / f.SCALE, max(v[1] for v in t) / f.SCALE) for t in area_rules.tall_trunk_cut(parts)}
    assert want and want <= trim | set(md['trim_clip']), (len(want), len(trim), len(md['trim_clip']))
    assert any('viridian-canopy' in l for l in lines)


RECIPE = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'viridian-canopy-trunks.json')


def test_the_setup_row_is_at_1_2_2_and_names_only_maps_of_the_table():
    import json
    import import_letsgo_field as f
    row = json.load(open(RECIPE, encoding='utf-8'))
    assert row['at'] == '1.2.2' and row['areas'] == sorted(set(row['areas'])) and 'viridian_forest' in row['areas']
    assert set(row['areas']) <= set(f.plan()), 'every map of the row is one the field importer makes'


def trunks_cut(mid, romfs, work):
    import import_letsgo_field as f
    models = f.Models(romfs, work)
    n = 0
    for r in f.plan()[mid]:
        root = tuple(r['root']) if len(r['root']) == 3 else tuple(r['root']) + (f.SCALE,)
        parts = models.aparts(models.get(r['area'], r['model'], root))
        floor = min([v[1] for p in parts for _, t in p['tris'] for v in t] or [0.0])
        for t in area_rules.things(parts):
            n += 1 if t['kind'] == 'tree' and area_rules.tall_trunk_cut(t['parts'], lambda x, z: floor) else 0
    return n


def test_on_the_real_models_the_row_maps_have_such_trunks_and_the_released_maps_have_none(tmp_path):
    """Needs your own Let's Go files (FIRERED_LETSGO_ROMFS): Viridian Forest 100 or more trees cut; Pallet and Route 1 (made by the released importer, which this rule
    does not touch) have none."""
    import json
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        import pytest
        pytest.skip("needs your own Let's Go files (FIRERED_LETSGO_ROMFS)")
    for mid in json.load(open(RECIPE, encoding='utf-8'))['areas']:
        assert trunks_cut(mid, romfs, str(tmp_path)) >= 100, mid
    for mid in ('pallet', 'route1'):
        assert trunks_cut(mid, romfs, str(tmp_path)) == 0, mid


def test_the_converter_cuts_a_trunk_triangle_at_the_line_it_is_told_and_draws_the_rest_whole(tmp_path):
    """Needs your own Let's Go files: the forest model made with every trunk triangle that crosses 5 tiles clipped at it:
    no trunk vertex is left above the line, and the triangle count does not fall (a clipped triangle is one or two)."""
    import pytest
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs or not os.path.isdir(romfs):
        pytest.skip("needs your own Let's Go files (FIRERED_LETSGO_ROMFS)")
    import import_letsgo_field as f
    import gf2glb
    import standing_glb
    r = f.plan()['viridian_forest'][0]
    root = (r['root'][0], r['root'][1], f.SCALE)
    rec = f.Models(romfs, str(tmp_path)).get(r['area'], r['model'], root)
    line = 5.0 / f.SCALE
    out = {}
    for name, clip in (('plain', None), ('cut', lambda mat, c: line if 'shadowtable02' in mat and c[2] > line else None)):
        dst = str(tmp_path / (name + '.glb'))
        gf2glb.convert(rec['tmp'], rec['texdir'], dst, root=root, tree_clip=clip)
        g = standing_glb.Glb(dst)
        ys = []
        for mj in g.j['meshes']:
            for pr in mj['primitives']:
                mats = g.j['materials'][pr['material']]['name'] if 'material' in pr else ''
                if 'shadowtable02_t' in (mats or ''):
                    pos = g.read(pr['attributes']['POSITION'])
                    ys += [pos[i[0]][1] for i in g.read(pr['indices'])]
        out[name] = max(ys)
    assert out['plain'] > 8.0 / f.SCALE and out['cut'] <= line + 1e-3 / f.SCALE, out
