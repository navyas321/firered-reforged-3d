"""SF-14: a building no door places is fitted to its FireRed footprint: shifted up to two cells and scaled along one axis by up to
15%, never cut; a building that no such fit clears is left (None after the limit). Made-up map, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def wall_box(x0, x1, z0, z1, h=1.5):
    """The four standing walls of a box (tiles), each two triangles, as one building part."""
    tris = []
    for (ax, az), (bx, bz) in (((x0, z0), (x1, z0)), ((x1, z0), (x1, z1)), ((x1, z1), (x0, z1)), ((x0, z1), (x0, z0))):
        tris.append(('wall', ((ax, 0.0, az), (bx, 0.0, bz), (bx, h, bz))))
        tris.append(('wall', ((ax, 0.0, az), (bx, h, bz), (ax, h, az))))
    tris.append(('roof', ((x0, h, z0), (x1, h, z0), (x1, h, z1))))
    tris.append(('roof', ((x0, h, z0), (x1, h, z1), (x0, h, z1))))
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(key=(0, 0), kind='building', tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), centre=((x0 + x1) / 2, (z0 + z1) / 2))


def test_sf14_a_building_one_cell_off_its_footprint_is_shifted_onto_it_and_one_too_wide_is_scaled():
    fm = dict(tiles=['........', '..XXX...', '..XXX...', '........', '........'])
    ground = lambda x, z: 0.0
    # Walls drawn one cell east of the blocking footprint (x 2..4 on the map): shifted back, nothing left on a cell one walks on.
    f = area_rules.footprint_fit([wall_box(3.6, 6.6, 0.6, 2.4)], fm, ground)
    assert f is not None and f['before'] > 0 and f['after'] == 0
    assert abs(f['dx']) <= 2 and abs(f['dz']) <= 2 and 0.85 <= f['kx'] <= 1.15 and 0.85 <= f['kz'] <= 1.15
    moved = area_rules.moved_part(wall_box(3.6, 6.6, 0.6, 2.4), f)
    assert moved["bbox"][1] < 5.3 and moved["bbox"][0] >= 1.4
    # A building already on its footprint needs no fit; one twice the size cannot be fitted within 15%: left, with cells over.
    assert area_rules.footprint_fit([wall_box(1.6, 4.4, 0.6, 2.4)], fm, ground) is None
    big = area_rules.footprint_fit([wall_box(-1.0, 7.0, -1.0, 4.0)], fm, ground)
    assert big is not None and big['after'] > 0


def test_sf15_a_tree_on_a_blocked_cell_is_scaled_down_until_its_crown_leaves_the_open_cells():
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])
    ground = lambda x, z: 0.0
    # trunk (miki) on the blocked cell (2, 2); a low crown disc 2.3 across (reaches 1.6 from the middle: over four open cells), 1 tile up
    n = 12
    tris = [('miki', ((1.9, 0.0, 1.9), (2.1, 0.0, 1.9), (2.1, 1.0, 2.1)))]
    import math
    for i in range(n):
        a, b = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        r = 1.6
        tris.append(('happa', ((2.0, 1.0, 2.0), (2.0 + r * math.cos(a), 1.0, 2.0 + r * math.sin(a)), (2.0 + r * math.cos(b), 1.0, 2.0 + r * math.sin(b)))))
    part = dict(key=(0, 0), kind='tree', tris=tris, bbox=(0.4, 3.6, 0.4, 3.6), centre=(2.0, 2.0))
    f = area_rules.tree_fit([part], fm, ground)
    assert f is not None and f['before'] > 0
    assert f['after'] == 0 or f['kx'] == 0.85          # cleared, or best at the 15% limit (logged for a decision)
    assert 0.85 <= f['kx'] == f['kz'] <= 1.0

def test_k1_a_gates_walk_material_roof_counts_when_strict_and_a_walk_part_that_touches_a_building_is_its_own():
    # Maps batch 1 (the report's own measure): a roof or step drawn with a `walk` material stands over the cells one walks on all the same.
    fm = dict(tiles=['........', '........', '..XX....', '........', '........'])
    ground = lambda x, z: 0.0
    house = wall_box(1.6, 3.4, 1.6, 2.4)
    roof = wall_box(1.6, 3.4, 2.6, 4.0, h=1.0)
    roof.update(key=(0, 1), kind='walk')
    roof['tris'] = [('lighttable', t) for _, t in roof['tris']]
    plain = area_rules.footprint_fit([house, roof], fm, ground)
    strict = area_rules.footprint_fit([house, roof], fm, ground, strict=True)
    assert plain is None, 'before: the walk material is not counted'
    assert strict is not None and strict['before'] > 0
    assert len(area_rules.building_clusters([house, roof], strict=True)) == 1
    assert [len(c) for c in area_rules.building_clusters([house, roof])] == [1]
    assert area_rules.building_clusters([roof], strict=True) == []
