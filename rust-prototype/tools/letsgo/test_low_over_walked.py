"""BUG-2601b098: a fence, a gate's wall and a prop over walked cells are cut as trees are; a fence ends at the cell's edge with a whole post. Made-up map, the step run to
its end over written files. No game files."""
import json
import os
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules  # noqa: E402
import low_over_walked  # noqa: E402
import world_fit  # noqa: E402
import gf2glb  # noqa: E402
import terrain  # noqa: E402

TILES = ['......', '...XXX', '......']      # row 1: x 3..5 blocked
FENCE, WALL, PROP = 'roadfence01_com', 'house01_wall', 'roadbench02_prop'


def quads_of(x0, x1, y0, y1, z0, z1):
    """The six faces of a box."""
    c = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    return [[c[i] for i in f] for f in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))]


def write(path, things, twice=None):
    """`things`: (material, [box]); `twice`: (material, box, (dx, dz)) one mesh drawn by two nodes."""
    g = gf2glb.GLB()

    def mesh(mat, boxes):
        mi = g.material(mat, None, False, False, color=(0.5, 0.5, 0.5, 1.0), extras=dict(kind=1, shader='x', tex=[], cloud=-1))
        pos, idx = [], []
        for box in boxes:
            for quad in quads_of(*box):
                base = len(pos)
                pos += quad
                idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        prim = dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(idx, 'SCALAR', comp=5125, target=34963), material=mi, mode=4)
        g.j['meshes'].append(dict(primitives=[prim]))
        return len(g.j['meshes']) - 1

    def node(m, move=None):
        g.j['nodes'].append(dict(name='n%d' % len(g.j['nodes']), mesh=m, **({'translation': [move[0], 0.0, move[1]]} if move else {})))
        g.j['scenes'][0]['nodes'].append(len(g.j['nodes']) - 1)
    for mat, boxes in things:
        node(mesh(mat, boxes))
    if twice:
        m = mesh(twice[0], [twice[1]])
        node(m)
        node(m, twice[2])
    g.save(path)


def run(things, twice=None, doors=(), slope=0.0):
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    write(path, things, twice)
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[slope * x for x in range(6)] for _ in range(3)]), f)
    fm = dict(tiles=TILES, map_type='MAP_TYPE_TOWN')
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    ground = lambda x, z: terrain.sample(1, [[slope * i for i in range(6)] for _ in range(3)], x, z)
    before = low_over_walked.named([path], fm, ground, set(doors))
    changed = low_over_walked.apply(out, 't', fm, entry, log=lambda s: None, doors=doors)
    tris = [(m, t) for _, m, t in world_fit.glb_triangles(path, materials=True)]
    return before, low_over_walked.named([path], fm, ground, set(doors)), changed, tris, entry


def xs(tris, mat):
    return [v[0] for m, t in tris if m.startswith(mat) for v in t]


def test_a_gate_wall_and_a_prop_over_walked_cells_go_and_what_is_over_head_stays():
    before, after, changed, tris, entry = run([(WALL, [(0.6, 1.4, 0.0, 3.0, 0.6, 1.4)]), (PROP, [(4.6, 5.4, 0.0, 0.8, -0.4, 0.4)])])
    assert before == {(1, 1), (5, 0)} and after == set() and changed and entry['scenes'][0]['sha256'] != 'old', (before, after)
    wall = [t for m, t in tris if m.startswith(WALL) and max(v[1] for v in t) > world_fit.HIGH]      # (the box's underside lies on the ground)
    assert wall and min(min(v[1] for v in t) for t in wall if all(0.5 < v[0] < 1.5 and 0.5 < v[2] < 1.5 for v in t)) >= world_fit.HEAD - 1e-4
    assert not [t for m, t in tris if m.startswith(PROP) and max(v[1] for v in t) > world_fit.HIGH]


def test_a_fence_ends_at_the_cell_edge_with_a_whole_post():
    # a fat rail from the blocked cell (3, 1) into the walked cell (2, 1), a post at x 2.0 (in it) and one at x 4.0
    rail = (1.6, 4.2, 0.4, 0.6, 0.7, 1.3)
    before, after, changed, tris, _ = run([(FENCE, [rail, (1.9, 2.1, 0.0, 0.9, 0.9, 1.1), (3.9, 4.1, 0.0, 0.9, 0.9, 1.1)])])
    assert (2, 1) in before and after == set() and changed, (before, after)
    low = [v for m, t in tris if max(v_[1] for v_ in t) > world_fit.HIGH for v in t if v[0] < 2.45]
    assert not low, low
    posts = sorted({round(v[0], 2) for m, t in tris for v in t if v[1] in (0.0, 0.9) and v[0] < 3.0})
    assert posts == [2.52, 2.72], posts      # the whole post, moved to the edge
    assert max(xs(tris, FENCE)) == pytest.approx(4.2)


def test_a_door_cell_keeps_its_wall():
    before, after, changed, _, _ = run([(WALL, [(0.6, 1.4, 0.0, 3.0, 0.6, 1.4)])], doors=[(1, 1)])
    assert before == set() and not changed


def test_one_thing_drawn_twice_is_cut_only_where_it_is_over_a_walked_cell():
    before, after, changed, tris, _ = run([], twice=(PROP, (3.6, 4.4, 0.0, 0.8, 0.6, 1.4), (-3.0, 0.0)))
    assert before == {(1, 1)} and after == set() and changed
    up = [t for m, t in tris if max(v[1] for v in t) > world_fit.HIGH]
    assert min(v[0] for t in up for v in t) == pytest.approx(3.6) and len(up) == 10


def test_on_a_slope_no_part_is_left_that_the_census_counts():
    before, after, changed, _, _ = run([(WALL, [(0.2, 3.3, 0.0, 3.0, 0.6, 1.4)])], slope=0.2)
    assert before and after == set() and changed, (before, after)


def test_the_wet_pass_runs_it_on_every_map():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    assert 'low_over_walked.apply(out, mid, maps_[mid], ' in src


def test_with_the_maps_as_the_wet_pass_hands_them_a_way_in_keeps_its_wall():
    # apply(maps=...): the ways in are read by world_fit.entries from the map's warps, as the import does
    out = tempfile.mkdtemp()
    write(os.path.join(out, 't_0.glb'), [(WALL, [(0.6, 1.4, 0.0, 3.0, 0.6, 1.4)])])
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[0.0] * 6 for _ in range(3)]), f)
    fm = dict(id='t', tiles=TILES, map_type='MAP_TYPE_TOWN', warps=[dict(at=[1, 1], map='h')], connections=[], behaviors=[0] * 18)
    maps = dict(t=fm, h=dict(indoor=True, tilesets=[]))
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    assert not low_over_walked.apply(out, 't', fm, entry, log=lambda s: None, maps=maps)
    # the same wall with no way in there is cut
    assert low_over_walked.apply(out, 't', dict(fm, warps=[]), entry, log=lambda s: None, maps=maps) and entry['scenes'][0]['sha256'] != 'old'


def test_a_sea_rock_is_cut_from_the_walked_cells_though_its_name_reads_as_water():
    # Route 16's, 17's and 18's shore: Let's Go's searock02_com is water-kind by its name ('^sea'), so no standing rule saw it and it stood in the cells he walks.
    before, after, changed, tris, _ = run([('searock02_com', [(0.5, 1.5, -1.0, 0.7, 0.5, 1.5), (3.0, 4.0, -1.0, 0.7, 0.5, 1.5)]),
                                           ('sea_com', [(0.5, 1.5, -0.5, -0.5, 0.5, 1.5)])])
    assert before == {(1, 1)}
    assert not after
    assert changed
    rock = [v for m, t in tris if m.startswith('searock') for v in t]
    assert any(v[0] > 2.9 for v in rock), 'the rock off the walked cells stays'
    assert any(m.startswith('sea_com') for m, _ in tris), 'the sea itself stays'


def test_a_sea_rock_over_a_surfed_cell_goes_whole_and_firereds_own_stays():
    # BUG-d7776c1a, second round: only walked cells were cleared, so Let's Go's rocks stood where one surfs (Route 17 (3, 138)), and a rock sliced at a cell's edge
    # left slabs and blades. A rock over a cell he walks or surfs goes whole; one over water FireRed blocks (its own sea rock) stays as it is.
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    # over the surfed cell (1, 1) and reaching into the blocked (2, 1); and wholly over the blocked (4, 1)
    write(path, [('searock02_com', [(1.0, 1.9, -0.5, 0.7, 0.6, 1.4), (3.6, 4.4, -0.5, 0.7, 0.6, 1.4)])])
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[0.0] * 6 for _ in range(3)]), f)
    cells = [0x400 if (x, z) in ((2, 1), (4, 1)) else 0 for z in range(3) for x in range(6)]
    fm = dict(tiles=['......', 'WWWWWW', '......'], cells=cells, map_type='MAP_TYPE_ROUTE')
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    assert low_over_walked.apply(out, 't', fm, entry, log=lambda s: None) and entry['scenes'][0]['sha256'] != 'old'
    xs = sorted({round(v[0], 3) for _, t, _ in harbour_rules.triangles_uv(path) for v in t})
    assert xs == [3.6, 4.4], 'the whole rock over the surfed cell is gone and the other is untouched: %s' % xs


def test_a_sea_rock_that_holds_one_of_firereds_rock_cells_stays():
    # Route 17 (1, 138), Route 21 and the Trainer Tower, measured: 54 of FireRed's own rock cells lay under a joined rock that also reached over a surfed cell,
    # and the whole rock went, leaving the cell bare water.
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    write(path, [('searock02_com', [(0.6, 2.4, -0.5, 0.7, 0.6, 1.4)])])      # over the surfed (1, 1) and FireRed's rock cell (2, 1)
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[0.0] * 6 for _ in range(3)]), f)
    cells = [0x400 if (x, z) == (2, 1) else 0 for z in range(3) for x in range(6)]
    fm = dict(tiles=['......', 'WWWWWW', '......'], cells=cells, map_type='MAP_TYPE_ROUTE')
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    low_over_walked.apply(out, 't', fm, entry, log=lambda s: None)
    assert {round(v[0], 3) for _, t, _ in harbour_rules.triangles_uv(path) for v in t} == {0.6, 2.4}


def test_a_rock_kept_for_firereds_cell_goes_under_the_water_where_one_surfs():
    # BUG-d7776c1a, third round: the reefs that hold FireRed's rock cells stayed whole and stood on surfed and walked cells (Route 17 (3, 138), Route 18 (8, 1)).
    # Their part over such a cell goes down to the rock's own foot; over FireRed's rock cell it stands as it was, and no triangle is taken (no slab, no hole).
    out = tempfile.mkdtemp()
    path = os.path.join(out, 't_0.glb')
    write(path, [('searock02_com', [(0.6, 2.4, -0.5, 0.7, 0.6, 1.4)])])      # over the surfed (1, 1) and FireRed's rock cell (2, 1)
    with open(os.path.join(out, 't_height.json'), 'w') as f:
        json.dump(dict(res=1, grid=[[0.0] * 6 for _ in range(3)]), f)
    cells = [0x400 if (x, z) == (2, 1) else 0 for z in range(3) for x in range(6)]
    fm = dict(tiles=['......', 'WWWWWW', '......'], cells=cells, map_type='MAP_TYPE_ROUTE')
    entry = dict(scenes=[dict(path='letsgo/t_0.glb', sha256='old')])
    faces = len(harbour_rules.triangles_uv(path))
    assert low_over_walked.apply(out, 't', fm, entry, log=lambda s: None)
    verts = [v for _, t, _ in harbour_rules.triangles_uv(path) for v in t]
    assert max(v[1] for v in verts if v[0] < 1.0) == pytest.approx(-0.5)
    assert max(v[1] for v in verts if v[0] > 2.0) == pytest.approx(0.7)
    assert len(harbour_rules.triangles_uv(path)) == faces


def test_a_file_of_many_pieces_is_read_without_being_copied_for_each():
    """The import's water step stood for minutes on Berry Forest (127 MB, some 9000 pieces): the whole buffer was copied for every accessor read."""
    import glob
    here = os.path.dirname(os.path.abspath(__file__))
    for path in glob.glob(os.path.join(here, '*.py')):
        if os.path.basename(path).startswith('test_'):
            continue
        with open(path, encoding='utf-8-sig') as f:
            assert '(j, bytes(b), ' not in f.read(), os.path.basename(path)
