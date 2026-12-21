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
    assert min(min(v[1] for v in t) for t in cut) >= 5.5 - area_rules.TRUNK_INSIDE - 1e-9, 'nothing below the line inside the crown'
    assert top(cut) == 9.0
    kept = [t for _, t in trunk(9.0)['tris'] if t not in cut]
    assert top(kept) <= 6.0 + 1e-9, 'the unit-high triangle that crosses the line (5.2) stays whole, the ones above go'


def test_a_trunk_not_a_tile_over_its_crown_is_left_alone():
    assert area_rules.tall_trunk_cut([trunk(6.0), crown(4.0, 5.5)]) == []


def test_a_tall_trunk_with_no_crown_of_its_own_is_cut_at_the_forests_usual_crown_height_over_its_foot():
    cut = area_rules.tall_trunk_cut([trunk(9.0)])
    assert cut and min(min(v[1] for v in t) for t in cut) >= area_rules.CROWNLESS_TOP - 1e-9
    assert area_rules.tall_trunk_cut([trunk(5.0)]) == [], 'a short crownless trunk stays'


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
    md = dict(shift={}, root=(0.0, 0.0, f.SCALE))
    f.tree_fits(md, parts, fm, lambda x, z: 0.0, lines.append, 'x', lambda t: 0.0, trim)
    want = {area_rules.tri_key(sum(v[0] for v in t) / 3 / f.SCALE, sum(v[2] for v in t) / 3 / f.SCALE, max(v[1] for v in t) / f.SCALE) for t in area_rules.tall_trunk_cut(parts)}
    assert want and want <= trim, (len(want), len(trim))
    assert any('viridian-canopy' in l for l in lines)
