"""A town tree the placed building covers is not drawn: its crown came out of Celadon's store front as a loose bush."""
import area_rules
import gf2glb
import scenery_kinds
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


def test_a_crown_is_cut_with_its_trunk_whatever_way_its_middle_rounds():
    """Route 18's stop (TreeCrownOwner): a tree under a gate's roof was cut whole but for one card triangle whose middle lies on a half hundredth (12580.875): the key
    made from the placed corners rounded one way, the key `drop` makes from the file's corners the other, so a crown stayed drawn with no trunk."""
    root = (-83.0, -49.5)
    raw = [  # model units, as the file has them: a trunk, then the card triangle of the stop and a second one that rounds apart
        ('area02_tree2_tree_miki', 'FieldStandard', (12590.0, 150.0, 5420.0), (12600.0, 342.5, 5430.0), (12580.0, 342.5, 5440.0)),
        ('tree001_newsha1', 'FieldTreeShader01', (12632.369140625, 297.0177917480469, 5379.302734375), (12567.7568359375, 321.951416015625, 5400.44482421875), (12542.4990234375, 261.2372131347656, 5367.517578125)),
        ('tree001_newsha1', 'FieldTreeShader01', (12506.501953125, 349.1586608886719, 5579.66357421875), (12484.953125, 421.587890625, 5517.21533203125), (12431.669921875, 319.29571533203125, 5548.51513671875))]
    place = lambda v: (v[0] * F.SCALE + root[0], v[1] * F.SCALE, v[2] * F.SCALE + root[1])
    parts = [_part('t%d' % i, 'tree', name, [tuple(place(v) for v in (a, b, c))]) for i, (name, _, a, b, c) in enumerate(raw)]
    roof = _part('house', 'building', 'house03', _quad(36.0, 50.0, 9.0, -2.0, 12.0))
    fm = {'tiles': ['.' * 60] * 30, 'behaviors': [0] * 1800}
    trim = set()
    F.tree_fits({'shift': {}, 'root': list(root)}, parts + [roof], fm, lambda x, z: 0.0, lambda line: None, 'route18', lambda t: 0.0, trim)
    cols = {0: [v for t in raw for v in t[2:]]}
    told = [gf2glb.tri_info(cols, (3 * i, 3 * i + 1, 3 * i + 2))[:3] for i in range(len(raw))]      # what `drop` is told of each
    drawn = [(raw[i][0], raw[i][1], (3 * i, 3 * i + 1, 3 * i + 2)) for i in range(len(raw)) if area_rules.tri_key(*told[i]) not in trim]
    cols[0] += [(0.0, 0.0, 0.0), (10.0, 200.0, 0.0), (0.0, 200.0, 10.0)]      # another tree's trunk in the same mesh, clear of the roof
    other = (raw[0][0], raw[0][1], (9, 10, 11))
    scenery_kinds.standing_pieces(drawn + [other], lambda v: cols[0][v], {3: 0, 4: 0, 5: 0, 6: 0, 7: 0, 8: 0})      # the step that stopped the import
    assert drawn == [], 'the crown goes with its trunk'


def test_the_part_of_a_crown_inside_a_house_is_cut_though_the_trunk_stands_at_its_wall():
    """BUG-79e5141d, third round: Route 8's tree (11.3, 2.0) stands at the gate's west wall, so it is not wholly under the roof, and its leaves hung inside the
    doorway. The triangles under the roof and well inside its edge go; those outside the wall, under the eave or above the roof stay."""
    fm = {'tiles': ['X' * 12] * 12, 'behaviors': [0] * 144}
    md = {'shift': {}, 'root': [0.0, 0.0]}
    trim = set()
    inside, outside = ((4.0, 3.0, 6.0), (4.4, 2.0, 6.0), (3.6, 2.0, 6.0)), ((0.8, 3.0, 6.0), (1.2, 2.0, 6.0), (0.4, 2.0, 6.0))
    eave, above = ((2.1, 3.0, 6.0), (2.2, 2.0, 6.0), (2.0, 2.0, 6.0)), ((4.0, 9.0, 6.0), (4.4, 8.0, 6.0), (3.6, 8.0, 6.0))
    trunk = _part('t', 'tree', 'tree_miki', [((2.0, 0.0, 6.0), (2.2, 1.5, 6.0), (1.8, 1.5, 6.0))])
    crown = _part('c', 'tree', 'tree001_newsha1', [inside, outside, eave, above])
    crown['centre'] = (2.0, 6.0)
    F.tree_fits(md, [trunk, crown, STORE], fm, lambda x, z: 0.0, lambda s: None, 'route8', lambda t: 0.0, trim)
    assert trim == {area_rules.tri_key(4.0 / F.SCALE, 6.0 / F.SCALE, 3.0 / F.SCALE)}


def test_a_city_of_roofs_gives_the_leaves_the_rule_names():
    """Saffron: a tree's leaves are asked against the building triangles over them only, and every leaf gets the answer of the rule told plainly: its middle
    and the four points round it each lie under a building triangle higher than the leaf."""
    import random
    r = random.Random(7)

    def tri(x, y, z, size):
        return tuple((x + r.uniform(-size, size), y + r.uniform(-size, size) / 4, z + r.uniform(-size, size)) for _ in range(3))
    city = [_part('h%d' % k, 'building', 'house', [tri(r.uniform(0, 40), r.uniform(1, 5), r.uniform(0, 40), 2.5) for _ in range(150)]) for k in range(4)]
    far = _part('far', 'building', 'house', _quad(300.0, 340.0, 9.0, 300.0, 340.0) * 20000)
    crown = _part('c', 'tree', 'newsha', [tri(r.uniform(5, 30), r.uniform(0, 5), r.uniform(5, 30), 0.3) for _ in range(300)] + [((2.0, 1.0, 2.0),) * 3])
    crowded = _part('d', 'tree', 'newsha', [tri(20.0 + r.uniform(-2, 2), 1.0, 20.0 + r.uniform(-2, 2), 0.2) for _ in range(700)])
    roofs = [(min(v[1] for v in t), t) for p in city for _, t in p['tris']]
    plain = [t for p in (crown, crowded) for _, t in p['tris'] if area_rules._well_under(
        [u for low, u in roofs if low > max(v[1] for v in t)], sum(v[0] for v in t) / 3, sum(v[2] for v in t) / 3, area_rules.ROOF_REACH)]
    assert 50 < len(plain) < 950, 'the made town has leaves of both kinds'
    assert area_rules.crown_inside([crown, crowded], city + [far]) == plain
    assert area_rules.crown_inside([crown], []) == [] and area_rules.crown_inside([], city) == []
