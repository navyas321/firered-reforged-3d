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
    # trunk (miki) on the blocked cell (2, 2); a low crown disc 1.0 from the middle (over four open cells; a scale to 85% clears it by the census sampler), 1 tile up
    n = 12
    tris = [('miki', ((1.9, 0.0, 1.9), (2.1, 0.0, 1.9), (2.1, 1.0, 2.1)))]
    import math
    for i in range(n):
        a, b = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        r = 1.0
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


def _tree_over_open_cells(crown_y):
    import math
    n = 12
    tris = [('miki', ((1.9, 0.0, 1.9), (2.1, 0.0, 1.9), (2.1, 1.0, 2.1)))]
    for i in range(n):
        a, b = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        r = 1.6
        tris.append(('happa', ((2.0, crown_y, 2.0), (2.0 + r * math.cos(a), crown_y, 2.0 + r * math.sin(a)), (2.0 + r * math.cos(b), crown_y, 2.0 + r * math.sin(b)))))
    return dict(key=(0, 0), kind='tree', tris=tris, bbox=(0.4, 3.6, 0.4, 3.6), centre=(2.0, 2.0))


def test_q1_a_tree_moved_whole_is_measured_at_the_place_it_is_drawn():
    # BUG-85342e11: a tree moves whole by its foot's move, so a crown 2.4 over the model's ground (above clearance: no cell under it is covered)
    # that the move lowers by 1.6 hangs 0.8 over the ground: SF-15 (tree_fit) and SF-5 (standing_samples_of) must see it there, not where the
    # model has it. On today's rule (each part by its own lift: none for the crown) the crown stood above head and was not measured as low.
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])
    part = _tree_over_open_cells(2.4)
    thing = dict(kind='tree', parts=[part], centre=(2.0, 2.0), bbox=part['bbox'])
    ground = lambda x, z: 0.0
    assert area_rules.foot_of(thing)[:3] == (1.9, 0.0, 1.9)
    assert area_rules.tree_fit([part], fm, ground) is None, 'where the model has it the crown is over head height'
    dy = -1.6
    f = area_rules.tree_fit([part], fm, lambda x, z: ground(x, z) - dy)
    assert f is not None and f['before'] > 0, 'moved whole, its crown is below head height over open cells'
    trunk_only = area_rules.standing_samples_of(thing, ground)
    low = area_rules.standing_samples_of(thing, ground, None, lambda t: dy)
    assert len(low) > len(trunk_only) + 20, 'the crown, moved down with its trunk, stands below head height'


def test_sf15_option_a_cuts_only_the_crown_below_head_height_over_cells_one_walks_on():
    # BUG-f7011e49: a tree no scale clears keeps its trunk and the rest of its crown; only the crown triangles below head height over a walkable
    # cell are taken away (never the trunk, never a triangle above head height, never one over the cell FireRed blocks).
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])
    ground = lambda x, z: 0.0
    low = _tree_over_open_cells(1.0)
    cut = area_rules.low_crown_cut([low], fm, ground)
    crown = [t for n, t in low['tris'] if n != 'miki']
    assert cut and all(t in crown for t in cut) and len(cut) < len(crown) + 1
    assert not any(t for n, t in low['tris'] if n == 'miki' and t in cut)
    assert area_rules.low_crown_cut([_tree_over_open_cells(2.4)], fm, ground) == [], 'a crown over head height is left'
    assert area_rules.tri_key(1.23456, 2.0, 3.999) == (1.23, 2.0, 4.0)


def test_sf15_counts_cover_by_the_census_sampler_so_a_steep_crown_card_is_seen():
    # BUG-f7011e49 / reports pr1188-crown-review: a crown card standing upright below head height crosses most squares of an open cell but has no
    # plan area; the plan sampler (tri_samples) never saw it, the census (low_samples) does. tree_fit must measure as the census does.
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])
    ground = lambda x, z: 0.0
    trunk = ('miki', ((1.9, 0.0, 1.9), (2.1, 0.0, 1.9), (2.1, 1.0, 2.1)))
    tris = [trunk]
    for x in (2.8, 3.05, 3.3):          # three upright cards along z over the open cell (3, 3): no plan area, 4 squares each by the census sampler
        tris += [('happa', ((x, 0.4, 2.6), (x, 1.3, 2.6), (x, 0.4, 3.4))), ('happa', ((x, 1.3, 2.6), (x, 1.3, 3.4), (x, 0.4, 3.4)))]
    part = dict(key=(0, 0), kind='tree', tris=tris, bbox=(1.9, 3.3, 1.9, 3.4), centre=(2.0, 2.0))
    assert not area_rules._cover_points([part], ground, False), 'the plan sampler sees nothing'
    assert area_rules._cover_points([part], ground, False, low=True)
    f = area_rules.tree_fit([part], fm, ground)
    assert f is not None and f['before'] > 0, 'the upright card over open cells below head height is counted'

def test_q1_thing_move_is_the_move_gf2glb_draws_for_the_foot_part():
    # BUG-85342e11 (Route 15 (9,14), Saffron Connection (5,33)): gf2glb moves a part the seat does not set down by `lift` at the part's middle PLUS
    # `thing_lift` (what stands on reshaped ground moves with it), and a tree, hedge or boulder moves whole by its foot part's move. SF-5 and SF-15
    # must measure that move: on the old rule (the lift at the part's box centre alone) the crown was measured where thing_lift had not yet lowered it.
    part = _tree_over_open_cells(2.4)
    thing = dict(kind='tree', parts=[part], centre=(2.0, 2.0), bbox=part['bbox'])
    s = 2.0
    lift = lambda x, z: 0.1
    thing_lift = lambda x, z: -0.5
    assert abs(area_rules.thing_move(thing, s, 0.0, 0.0, lift, None, thing_lift) - (0.1 - 0.5) * s) < 1e-9
    assert area_rules.thing_move(thing, s, 0.0, 0.0, lift, None, None) == 0.1 * s
    assert area_rules.thing_move(thing, s, 0.0, 0.0, None, None, None) == 0.0
    # seated: the ground the game draws under the foot, whatever the lifts say
    assert abs(area_rules.thing_move(thing, s, 0.0, 0.0, lift, lambda x, z: 0.25, thing_lift) - (0.25 * s - 0.0)) < 1e-9
    # the middle is the mean of the foot part's own vertices (gf2glb's), not its box centre
    seen = []
    area_rules.thing_move(thing, s, 0.0, 0.0, lambda x, z: seen.append((x, z)) or 0.0, None, None)
    vs = {(x, z) for _, tri in part['tris'] for x, _, z in tri}
    assert abs(seen[0][0] - sum(v[0] for v in vs) / len(vs) / s) < 1e-9


def _leaf_card(x0, y0, z0, size=0.3):
    """One leaf card of a bush's crown (tree06_01): four triangles of a folded quad that share the middle vertex and the corners."""
    m = (x0 + size / 2, y0 + size / 2, z0)
    a, b, c, d = (x0, y0, z0), (x0 + size, y0, z0), (x0 + size, y0 + size, z0), (x0, y0 + size, z0)
    return [('happa', (a, b, m)), ('happa', (b, c, m)), ('happa', (c, d, m)), ('happa', (d, a, m))]


def test_low_crown_cut_takes_a_whole_leaf_card_not_the_half_of_it():
    # BUG-70e70b97 (Route 18's gate, south): a bush of leaf cards on the edge of a walkable cell lost the triangles over the walkable side and kept the
    # rest, so half cards lay about beside the player. A card (a vertex-joined group of at most 8 triangles) goes whole when any triangle of it is cut.
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])           # the cell (2, 2) is blocked: x 1.5 .. 2.5; x < 1.5 is walkable
    ground = lambda x, z: 0.0
    straddling = _leaf_card(1.35, 0.3, 2.0)                                    # x 1.35 .. 1.65, 0.3 .. 0.6 high, over the edge
    inside = _leaf_card(1.7, 0.3, 2.0)                                         # x 1.7 .. 2.0: wholly over the blocked cell
    tris = straddling + inside
    part = dict(key=(0, 0), kind='tree', tris=tris, bbox=(1.35, 2.0, 1.9, 2.1), centre=(1.7, 2.0))
    cut = area_rules.low_crown_cut([part], fm, ground)
    assert cut, 'the card over the walkable cell is cut'
    card = [t for n, t in straddling]
    assert all(t in cut for t in card), 'the whole card goes, not the half of it'
    assert not any(t in cut for n, t in inside), 'a card wholly over the blocked cell stays'


def test_low_crown_cut_keeps_a_big_crown_at_triangle_level():
    # a crown surface (more than a card's triangles joined) is not taken whole by one cut triangle
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])
    ground = lambda x, z: 0.0
    tris = []
    for i in range(12):                                                         # a strip of 12 joined triangles from x 1.0 to 2.4, 0.5 high
        x = 1.0 + 0.12 * i
        tris.append(('happa', ((x, 0.5, 2.0), (x + 0.12, 0.5, 2.0), (x + 0.06, 0.5, 2.2))))
        tris.append(('happa', ((x + 0.12, 0.5, 2.0), (x + 0.18, 0.5, 2.2), (x + 0.06, 0.5, 2.2))))
    part = dict(key=(0, 0), kind='tree', tris=tris, bbox=(1.0, 3.2, 1.9, 2.2), centre=(2.0, 2.1))
    cut = area_rules.low_crown_cut([part], fm, ground)
    assert 0 < len(cut) < len(tris), 'the cut stays triangle by triangle on a large joined crown'


def test_every_trees_low_crown_over_walked_cells_is_cut_whatever_the_fit_measured():
    """BUG-f7011e49, BUG-c7f94c15 (1.3.1): the tree fit counts a cell as covered only from a share of its samples, the crown cut takes a triangle that has ONE
    sample over a walked cell. A tree on a blocked cell whose crown spills a hand's breadth over a walked cell (the fit finds nothing to fit) or whose fitted
    scale 'cleared' it by that count kept those triangles in the made files (Saffron, Routes 1 to 18, Viridian Forest: 122 cells). tree_fits now cuts
    every tree's crown by the rule on the parts as the fit leaves them, naming each triangle by the model's own (unmoved) place."""
    import import_letsgo_field as imp
    import math
    fm = dict(tiles=['.....', '.....', '..X..', '.....', '.....'])
    ground = lambda x, z: 0.0
    tris = [('miki', ((1.9, 0.0, 1.9), (2.1, 0.0, 1.9), (2.1, 1.0, 2.1)))]
    for i in range(12):
        a, b = 2 * math.pi * i / 12, 2 * math.pi * (i + 1) / 12
        r = 0.8
        tris.append(('happa', ((2.0, 1.0, 2.0), (2.0 + r * math.cos(a), 1.0, 2.0 + r * math.sin(a)), (2.0 + r * math.cos(b), 1.0, 2.0 + r * math.sin(b)))))
    part = dict(key=(0, 0), kind='tree', tris=tris, bbox=(1.2, 2.8, 1.2, 2.8), centre=(2.0, 2.0))
    assert area_rules.tree_fit([part], fm, ground) is None, 'the fit sees nothing to fit: the spill is under its share of samples'
    assert area_rules.low_crown_cut([part], fm, ground), 'but the rule takes triangles over the walked cell beside'
    trim = set()
    md = dict(root=(0.0, 0.0), shift={})
    imp.tree_fits(md, [part], fm, ground, lambda *a, **k: None, 'made_up', lambda t: 0.0, trim)
    want = {area_rules.tri_key(sum(v[0] for v in t) / 3 / imp.SCALE, sum(v[2] for v in t) / 3 / imp.SCALE, max(v[1] for v in t) / imp.SCALE) for t in area_rules.low_crown_cut([part], fm, ground)}
    assert want and want <= trim, (len(want), len(trim))


# ---- neighbour-crowns (1.3.1): a tree or a fence is measured against the cells the NEIGHBOURS let one walk on past the map's border ----

def _two_maps():
    """A (5 x 4, all open but the blocked cell (4, 1) at its right border) and B (3 x 4) to its right at offset 0; B's cell (1, 2) blocks, its (2, 3) is water."""
    a = dict(tiles=['.....', '....X', '.....', '.....'], connections=[dict(map='b', direction='right', offset=0)])
    b = dict(tiles=['...', '...', '.X.', '..W'], connections=[dict(map='a', direction='left', offset=0)])
    return a, {'a': a, 'b': b}


def test_beyond_walked_places_the_neighbours_walked_cells_by_the_connection_offset():
    a, maps = _two_maps()
    got = area_rules.beyond_walked(a, maps)
    assert (5, 0) in got and (7, 1) in got and (5, 2) in got, 'B cell (xb, zb) lies at (5 + xb, zb)'
    assert (6, 2) not in got and (7, 3) not in got, 'a blocking and a water cell of the neighbour are not walked'
    assert all(not (0 <= x < 5 and 0 <= z < 4) for x, z in got), 'only cells outside the map'
    b = maps['b']
    assert (-1, 0) in area_rules.beyond_walked(b, maps) and (-1, 1) not in area_rules.beyond_walked(b, maps), 'B sees A to its left: A (4, 1) blocks'
    off = dict(b, connections=[dict(map='a', direction='left', offset=1)])
    assert (-1, 1) in area_rules.beyond_walked(off, maps) and (-1, 2) not in area_rules.beyond_walked(off, maps), 'offset 1: A (4, 1) lies at (-1, 2) and blocks'


def test_beyond_walked_keeps_the_cells_only_to_a_depth():
    a, maps = _two_maps()
    far = dict(maps, b=dict(maps['b'], tiles=['.' * 30] * 4))
    got = area_rules.beyond_walked(a, far, depth=3)
    assert max(x for x, _ in got) == 5 + 2 and (8, 0) not in got


def test_walkable_counts_a_neighbours_cell_beyond_the_border_only_when_told():
    a, maps = _two_maps()
    assert not area_rules.walkable(a, 5, 0) and not area_rules.walkable(a, -1, 0)
    fm = area_rules.with_beyond(a, maps)
    assert area_rules.walkable(fm, 5, 0) and not area_rules.walkable(fm, 6, 2)
    assert area_rules.walkable(fm, 1, 1) and not area_rules.walkable(fm, 4, 1), 'inside the map FireRed\'s own cells decide'


def _crown_over(cell_x, cell_z):
    """A crown card 1.4 up, 0.4 tiles wide, centred on the given cell, of a tree whose trunk stands on (4, 1)."""
    tris = [('miki', ((3.9, 0.0, 0.9), (4.1, 0.0, 0.9), (4.1, 1.0, 1.1))),
            ('happa', ((cell_x - 0.2, 1.4, cell_z - 0.2), (cell_x + 0.2, 1.4, cell_z - 0.2), (cell_x, 1.4, cell_z + 0.2)))]
    return dict(key=(0, 0), kind='tree', tris=tris, bbox=(3.8, cell_x + 0.2, 0.8, cell_z + 0.2), centre=(4.0, 1.0))


def test_a_crown_over_a_neighbours_walked_cell_is_cut_but_over_its_blocked_cell_it_stays():
    a, maps = _two_maps()
    fm = area_rules.with_beyond(a, maps)
    ground = lambda x, z: 0.0
    over_walked = _crown_over(5.0, 0.0)
    assert not area_rules.low_crown_cut([over_walked], a, ground), 'measured on this map alone it hangs over nothing'
    assert len(area_rules.low_crown_cut([over_walked], fm, ground)) == 1
    over_blocked = _crown_over(6.0, 2.0)
    assert not area_rules.low_crown_cut([over_blocked], fm, ground), 'B blocks (6, 2): nothing walks under it'


def test_the_tree_fit_runs_with_the_neighbours_cells_and_the_import_trims_the_crown_over_them():
    import import_letsgo_field as imp
    a, maps = _two_maps()
    fm = area_rules.with_beyond(a, maps)
    ground = lambda x, z: 0.0
    part = _crown_over(5.0, 0.0)
    trim = set()
    md = dict(root=(0.0, 0.0), shift={})
    imp.tree_fits(md, [part], fm, ground, lambda *a, **k: None, 'made_up', lambda t: 0.0, trim)
    want = {area_rules.tri_key(sum(v[0] for v in t) / 3 / imp.SCALE, sum(v[2] for v in t) / 3 / imp.SCALE, max(v[1] for v in t) / imp.SCALE) for t in area_rules.low_crown_cut([part], fm, ground)}
    assert want and want <= trim
    plain = set()
    imp.tree_fits(dict(root=(0.0, 0.0), shift={}), [part], a, ground, lambda *a, **k: None, 'made_up', lambda t: 0.0, plain)
    assert not plain, 'without the neighbour the same tree is left alone'


def test_a_fence_over_a_neighbours_walked_cell_is_cut():
    a, maps = _two_maps()
    fm = area_rules.with_beyond(a, maps)
    ground = lambda x, z: 0.0
    # a rail 0.5 high lying across cell (5, 0), a rail across the blocked cell (6, 2) of the neighbour
    rail = lambda cx, cz: dict(key=(cx, cz), kind='fence', tris=[('rail', ((cx - 0.5, 0.5, cz - 0.4), (cx + 0.5, 0.5, cz - 0.4), (cx + 0.5, 0.5, cz + 0.4))),
                                                                  ('rail', ((cx - 0.5, 0.5, cz - 0.4), (cx + 0.5, 0.5, cz + 0.4), (cx - 0.5, 0.5, cz + 0.4)))],
                               bbox=(cx - 0.5, cx + 0.5, cz - 0.4, cz + 0.4), centre=(cx, cz))
    assert not area_rules.fence_cut([rail(5.0, 0.0)], a, ground)
    assert area_rules.fence_cut([rail(5.0, 0.0)], fm, ground), 'a neighbour\'s walked cell has a fence in it: cut'
    assert not area_rules.fence_cut([rail(6.0, 2.0)], fm, ground), 'the neighbour blocks that cell'
