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
