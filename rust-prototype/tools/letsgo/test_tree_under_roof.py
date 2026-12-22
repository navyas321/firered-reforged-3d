"""A town tree the placed building covers is not drawn: its crown came out of Celadon's store front as a loose bush."""
import area_rules
import import_letsgo_field as F


def _quad(x0, x1, y, z0, z1):
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def _part(key, kind, name, tris):
    pts = [v for t in tris for v in t]
    return {'key': key, 'kind': kind, 'centre': (sum(p[0] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts)),
            'bbox': (min(p[0] for p in pts), max(p[0] for p in pts), min(p[2] for p in pts), max(p[2] for p in pts)),
            'tris': [(name, t) for t in tris]}


def _tree(z):
    return _part('t%d' % int(z * 10), 'tree', 'tree_miki', [((5.0, 0.0, z), (5.2, 1.5, z), (4.8, 1.5, z)), ((5.0, 3.0, z), (5.4, 2.0, z), (4.6, 2.0, z))])


STORE = _part('store', 'building', 'house03', _quad(2.0, 9.0, 7.0, 2.0, 8.0))


def test_a_trunk_well_inside_the_roof_is_in_the_building():
    assert area_rules.tree_under_roof([_tree(6.0)], [STORE])


def test_a_tree_beside_the_house_or_under_its_eaves_stays():
    assert not area_rules.tree_under_roof([_tree(8.5)], [STORE])
    assert not area_rules.tree_under_roof([_tree(7.9)], [STORE])      # under the edge of the roof
    low = _part('porch', 'building', 'house03', _quad(2.0, 9.0, 2.5, 2.0, 8.0))
    assert not area_rules.tree_under_roof([_tree(6.0)], [low])        # nothing over the whole tree


def test_a_crown_above_the_roof_does_not_keep_a_trunk_inside_the_house():
    crown = _part('c', 'tree', 'tree001_newsha1', [((5.0, 8.7, 6.0), (6.0, 5.5, 6.0), (4.0, 5.5, 6.0))])
    assert area_rules.tree_under_roof([_tree(6.0), crown], [STORE])


def test_the_tree_step_cuts_the_whole_covered_tree():
    fm = {'tiles': ['.' * 12] * 12, 'behaviors': [0] * 144}
    md = {'shift': {}, 'root': [0.0, 0.0]}
    trim, said = set(), []
    tree = _tree(6.0)
    F.tree_fits(md, [tree, STORE], fm, lambda x, z: 0.0, said.append, 'celadon', lambda t: 0.0, trim)
    assert len(trim) == 2
    assert any('inside a building' in s for s in said)


def test_a_tree_under_a_placed_house_is_found_where_the_house_stands(tmp_path):
    """Route 8's hut, measured: placed over x 9.2..14.2, z 1.8..5.2, its roof 7.47 high, over the trunk at (11.8, 2.2) that tops out at 5.85; the model's own house
    list did not reach the trunk."""
    from test_tower_back import _glb
    path = _glb(tmp_path / 'hut.glb', [('roof', [[(9.2, 7.47, 1.79), (14.2, 7.47, 1.79), (14.2, 7.47, 5.19), (9.2, 7.47, 5.19)]])])
    trunk = _part('t', 'tree', 'area02_tree2_tree_miki', [((11.45, 4.76, 1.93), (12.18, 5.85, 2.46), (11.8, 5.0, 2.2))])
    assert not area_rules.tree_under_roof([trunk], [STORE])
    assert F.under_placed([trunk], F.placed_roofs([path]), 0.0)
    assert not F.under_placed([trunk], F.placed_roofs([path]), 3.0), 'a trunk drawn above the roof is not under it'
    assert not F.under_placed([trunk], [], 0.0)
