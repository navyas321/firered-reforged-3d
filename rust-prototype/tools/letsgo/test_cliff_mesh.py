"""BUG-a30905d0 (cliff_mesh): a Sevii island's walls are the donor's cliff pieces on one band grid, closed at every seam and corner.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_cliff_mesh.py"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cliff_mesh  # noqa: E402
import stand_in  # noqa: E402

MATS = {1: 'cliff02_a_grass|cliff02_a', 2: 'cliff02_a_grass|cliff02_a', 3: 'cliff03_a_soil|cliff03_a'}


def donor():
    """Three stacked nodes (a terrace each, a tile high) facing +x along z, cells 0..7 wide, each cell three rows with a bulge in the middle row."""
    out = []
    for band in (1, 2, 3):
        y0 = -1.6 + (band - 1) * 1.0
        for cz in range(8):
            for dz in (0, 1):
                z0 = cz - .5 + dz * .5
                rows = [(y0, 0.0), (y0 + .5, 0.08 + .02 * (cz % 3)), (y0 + .88, 0.0), (y0 + 1.0, 0.0)]      # the last pair is the grass lip, which the importer rebuilds
                for (ya, wa), (yb, wb) in zip(rows, rows[1:]):
                    x = lambda w: 10.0 + w + (band - 1) * 0.3
                    a, b, c, d = (x(wa), ya, z0), (x(wb), yb, z0), (x(wa), ya, z0 + .5), (x(wb), yb, z0 + .5)
                    uv = lambda p: (p[2] * .25, p[1] * .25)
                    for tri in ((a, b, c), (c, b, d)):
                        out.append((MATS[band], list(tri), [uv(p) for p in tri], 'town009_00_cliff_0%d_001' % band))
    return out


def island(n=7, wall=range(2, 5)):
    fm = dict(tiles=['.' * n for _ in range(n)])
    cells = {(x, z) for x in wall for z in wall}
    return fm, (lambda x, z: (x, z) in cells), cells


LOOKS = dict(floor='f', wall='m', top='t', wall_height=2.9)


def build(fm, is_wall, ground=lambda x, z: 0.0):
    t = cliff_mesh.band_templates(donor())
    assert t, 'templates'
    return t, cliff_mesh.mesh_faces(fm, ground, LOOKS, is_wall, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs)


def _edges(tris):
    pts = {}
    key = lambda p: tuple(round(c, 5) for c in p)
    es = []
    for t in tris:
        k = [key(p) for p in t]
        for i in range(3):
            if k[i] != k[(i + 1) % 3]:      # a zero-length edge (a bevel quad that is a triangle) is no edge
                es.append((k[i], k[(i + 1) % 3]))
            pts[k[i]] = 1
    return es, list(pts)


def _split(es, pts):
    """Each edge cut at the points that lie on it (a point is looked for in the cells of a 0.5 grid the edge passes through)."""
    grid = {}
    for p in pts:
        grid.setdefault(tuple(math.floor(c * 2) for c in p), []).append(p)
    out = []
    for a, b in es:
        on = []
        lo = [math.floor(min(a[i], b[i]) * 2 - 1e-3) for i in range(3)]
        hi = [math.floor(max(a[i], b[i]) * 2 + 1e-3) for i in range(3)]
        for kx in range(lo[0], hi[0] + 1):
            for ky in range(lo[1], hi[1] + 1):
                for kz in range(lo[2], hi[2] + 1):
                    for p in grid.get((kx, ky, kz), ()):
                        if p in (a, b):
                            continue
                        ab = [b[i] - a[i] for i in range(3)]
                        ap = [p[i] - a[i] for i in range(3)]
                        l2 = sum(c * c for c in ab)
                        tt = sum(ab[i] * ap[i] for i in range(3)) / l2 if l2 else -1
                        if 0 < tt < 1 and math.dist([a[i] + ab[i] * tt for i in range(3)], p) < 1e-4:
                            on.append((tt, p))
        chain = [a] + [p for _, p in sorted(on)] + [b]
        out += list(zip(chain, chain[1:]))
    return out


def test_every_piece_comes_from_the_donors_cliff_nodes():
    t, (made, meshes, grid) = build(*island()[:2])
    assert set(meshes) <= set(MATS.values())
    uvs = [p for _, _, uv, _ in donor() for p in uv]
    lo, hi = (min(p[0] for p in uvs), min(p[1] for p in uvs)), (max(p[0] for p in uvs), max(p[1] for p in uvs))
    for band, variants in t.items():
        for v in variants:
            assert v['pieces'] and all(m in MATS.values() for m, _, _ in v['pieces'])
            for _, _, uv in v['pieces']:
                assert all(lo[0] - 1e-9 <= p[0] <= hi[0] + 1e-9 and lo[1] - 1e-9 <= p[1] <= hi[1] + 1e-9 for p in uv)      # inside the donor's own picture coordinates


def test_all_bands_of_a_map_stand_on_one_grid_and_the_walls_are_the_donors_height():
    fm, is_wall, cells = island()
    t, (made, meshes, grid) = build(fm, is_wall)
    ys = [p[1] for tris in meshes.values() for verts, _ in tris for p in verts] + [p[1] for quad in made['top'] for p in quad]      # the sides and the lids with their lips
    assert abs(max(ys) - 2.9) < 1e-6 and abs(min(ys)) < 1e-6
    lid = {round(q[1], 6) for quad in made['top'] if len({round(p[1], 6) for p in quad}) == 1 for q in quad}      # the lids lie flat; the lips are not flat
    assert lid == {round(grid['n'] * grid['bh'], 6)}
    # a joint is where one band's pieces end and the next's begin: every cell's sides have the same joints (a post's joints may stand a little off the grid level,
    # but each level has joints on it somewhere, and the top is the lid)
    joints = set()
    for tris in meshes.values():
        for verts, _ in tris:
            for p in verts:
                k = p[1] / grid['bh']
                if abs(k - round(k)) < 1e-6:
                    joints.add(round(k))
    joints |= {round(q[1] / grid['bh']) for quad in made['top'] for q in quad if abs(q[1] / grid['bh'] - round(q[1] / grid['bh'])) < 1e-6}
    assert joints == set(range(grid['n'] + 1))


def test_no_wall_edge_is_left_without_a_neighbour_face():
    fm, is_wall, cells = island()
    t, (made, meshes, grid) = build(fm, is_wall)
    tris = [verts for ts in meshes.values() for verts, _ in ts] + [[q[0], q[1], q[2]] for q in made['top']] + [[q[0], q[2], q[3]] for q in made['top']]
    es, pts = _edges(tris)
    es = _split(es, pts)
    count = {}
    for a, b in es:
        count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    open_ = [e for e, n in count.items() if n == 1 and not all(abs(p[1]) < 1e-6 for p in e)]
    assert open_ == [], '%d wall edges without a neighbour face' % len(open_)


def test_an_l_shaped_wall_with_inner_and_outer_corners_is_closed_too():
    n = 8
    cells = {(x, z) for x in range(1, 6) for z in range(1, 3)} | {(x, z) for x in range(1, 3) for z in range(3, 7)}
    fm = dict(tiles=['.' * n for _ in range(n)])
    t, (made, meshes, grid) = build(fm, lambda x, z: (x, z) in cells)
    tris = [verts for ts in meshes.values() for verts, _ in ts] + [[q[0], q[1], q[2]] for q in made['top']] + [[q[0], q[2], q[3]] for q in made['top']]
    es, pts = _edges(tris)
    count = {}
    for a, b in _split(es, pts):
        count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    assert [e for e, k in count.items() if k == 1 and not all(abs(p[1]) < 1e-6 for p in e)] == []


def test_every_piece_faces_out_of_its_wall():
    fm, is_wall, cells = island()
    t, (made, meshes, grid) = build(fm, is_wall)
    bad = 0
    for ts in meshes.values():
        for verts, _ in ts:
            c = [sum(p[i] for p in verts) / 3 for i in range(3)]
            n = [(verts[1][(i + 1) % 3] - verts[0][(i + 1) % 3]) * (verts[2][(i + 2) % 3] - verts[0][(i + 2) % 3]) - (verts[1][(i + 2) % 3] - verts[0][(i + 2) % 3]) * (verts[2][(i + 1) % 3] - verts[0][(i + 1) % 3]) for i in range(3)]
            # outward = away from the block's middle (3, 3), flat
            if n[0] * (c[0] - 3) + n[2] * (c[2] - 3) < 0:
                bad += 1
    assert bad == 0


def test_a_donor_without_two_cliff_nodes_gets_no_templates():
    assert cliff_mesh.band_templates([d for d in donor() if d[3].endswith('01_001')]) == {}


def test_a_wall_beside_a_higher_wall_is_closed_by_the_higher_ones_side_down_to_the_lower_lid():
    """The doubt before the import: wall cells of different heights side by side. The cell (2, 2) stands a band higher (its ground is a band higher)."""
    fm, is_wall, cells = island()
    bh = 2.9 / 3
    ground = lambda x, z: bh if (math.floor(x + .5), math.floor(z + .5)) == (2, 2) else 0.0
    t, (made, meshes, grid) = build(fm, is_wall, ground)
    assert grid['steps'] == 2        # its two sides toward the lower walls (3, 2) and (2, 3)
    tris = [verts for ts in meshes.values() for verts, _ in ts] + [[q[0], q[1], q[2]] for q in made['top']] + [[q[0], q[2], q[3]] for q in made['top']]
    es, pts = _edges(tris)
    count = {}
    for a, b in _split(es, pts):
        count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    # under the ground (its feet) nothing shows; any other edge with no neighbour is a gap
    open_ = [e for e, k in count.items() if k == 1 and not all(p[1] <= bh + 1e-6 for p in e)]
    assert open_ == [], '%d edges with no neighbour face' % len(open_)


def _pic_y(meshes, pic, lo, hi):
    return [(verts, uv) for mat, ts in meshes.items() if mat.endswith(pic) for verts, uv in ts if lo - 1e-6 <= sum(p[1] for p in verts) / 3 <= hi + 1e-6]


def test_only_a_lowest_band_that_stands_on_grass_wears_the_grass_footed_template_and_every_other_band_the_last():
    fm, is_wall, cells = island()
    for on_grass in (True, False):
        t, (made, meshes, grid) = cliff_mesh_build(fm, is_wall, grass=lambda x, z: on_grass)
        bh = grid['bh']
        low = _pic_y(meshes, '|cliff02_a', 0, bh - 0.15)      # a joint may stand 0.08 off its level
        assert bool(low) == on_grass, 'the first template is for grass only'
        assert not _pic_y(meshes, '|cliff02_a', bh + 0.15, 99), 'a band above the lowest never wears it'
        assert _pic_y(meshes, '|cliff03_a', bh + 0.15, 99), 'the last template is worn above'
        assert on_grass or _pic_y(meshes, '|cliff03_a', 0, bh - 0.15), 'on sand or water the lowest band wears the last one too'
    # no `grass` argument: every cell counts as grass (the old call keeps its first template at the foot)
    t, (made, meshes, grid) = build(fm, is_wall)
    assert _pic_y(meshes, '|cliff02_a', 0, grid['bh'])


def cliff_mesh_build(fm, is_wall, ground=lambda x, z: 0.0, **kw):
    t = cliff_mesh.band_templates(donor())
    return t, cliff_mesh.mesh_faces(fm, ground, LOOKS, is_wall, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs, **kw)


KIT_DONOR = [os.environ.get('FR3D_SEVII_DONOR_GLB', ''),
             os.path.join(HERE, '..', '..', '..', '..', 'fixer2-runs', 'sevii-terrace', 'assets', 'letsgo', 'cinnabar_island_5.glb'),
             r'C:\Users\navya\Downloads\workspace\firered-build\fixer2-runs\sevii-terrace\assets\letsgo\cinnabar_island_5.glb']


def test_the_green_of_the_lowest_band_falls_from_its_foot_to_its_top_with_the_kits_real_donor():
    """The owner's dark green bars: the cliff picture is green in its lower half; read by height (the side set) it must be green at the foot of the lowest
    band and fall to none at its top. Needs the kit's cinnabar_island_5.glb (FR3D_SEVII_DONOR_GLB, or the install's); skipped where it is not installed."""
    import pytest
    path = next((p for p in KIT_DONOR if p and os.path.exists(p)), None)
    if path is None:
        pytest.skip('the kit donor glb is not here')
    t = cliff_mesh.band_templates(stand_in.glb_faces(path, detail=True))
    assert t
    n = 9
    cells = {(x, z) for x in range(2, 7) for z in range(2, 7)}
    fm = dict(tiles=['.' * n for _ in range(n)])
    looks = dict(floor='f', wall='m', top='t', wall_height=2.55)
    made, meshes, grid = cliff_mesh.mesh_faces(fm, lambda x, z: 0.0, looks, lambda x, z: (x, z) in cells, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs)
    bh = grid['bh']
    green = [[0.0, 0.0] for _ in range(5)]
    for verts, uv in _pic_y(meshes, '|cliff02_area02', 0, bh):
        area = cliff_mesh._normal(verts)[1]
        fifth = min(4, int(sum(p[1] for p in verts) / 3 / bh * 5))
        green[fifth][0.5 <= (sum(q[1] for q in uv) / 3) % 1.0 < 1.0] += area
    share = [g / (r + g) if r + g else 0.0 for r, g in green]
    assert all(r + g > 0 for r, g in green)
    assert share[0] > 0.7 and share[4] < 0.2 and all(a >= b - 0.05 for a, b in zip(share, share[1:])), 'green share by fifths of height, foot to top: %s' % [round(s, 2) for s in share]


# ---- the shape (design SEVII-CLIFF-EDGES, steps 3 to 6 and 8) ----------------------------------------------------------------------------------------------------------

def block(x0, x1, z0, z1, size=14):
    """A wall block of cells x0..x1 by z0..z1 on flat ground in a size x size map: (fm, is_wall)."""
    cells = {(x, z) for x in range(x0, x1 + 1) for z in range(z0, z1 + 1)}
    return dict(tiles=['.' * size for _ in range(size)]), (lambda x, z: (x, z) in cells)


def _verts(meshes):
    return {tuple(round(c, 6) for c in p) for ts in meshes.values() for verts, _ in ts for p in verts}


def _lid_pts(made, y):
    return {tuple(round(c, 6) for c in p) for q in made['top'] if len({round(p[1], 6) for p in q}) == 1 for p in q if abs(p[1] - y) < 1e-6}


def test_two_builds_of_one_map_are_equal():
    fm, is_wall = block(2, 6, 2, 5)
    a = build(fm, is_wall)[1]
    b = build(fm, is_wall)[1]
    assert a[1] == b[1] and a[0]['top'] == b[0]['top']


def test_no_foot_vertex_stands_inside_a_wall_cell_and_the_feet_of_a_straight_run_stand_a_little_outside_by_post():
    fm, is_wall = block(2, 9, 2, 4)
    t, (made, meshes, grid) = build(fm, is_wall)
    foot = [p for p in _verts(meshes) if abs(p[1]) < 1e-6]
    assert foot
    for x, y, z in foot:
        assert not (2 - .5 + 1e-6 < x < 9 + .5 - 1e-6 and 2 - .5 + 1e-6 < z < 4 + .5 - 1e-6), 'a foot vertex inside the wall: %s' % ((x, z),)
    # the north run (side z-): its posts at x = 2.5 .. 8.5 are 0.00 to 0.20 outside the edge z = 1.5, and not all by the same amount
    out = {}
    for x, y, z in foot:
        for k in range(3, 9):
            if abs(x - (k - .5)) < 1e-6 and 1.3 - 1e-6 <= z <= 1.5 + 1e-6:
                out[k] = round(1.5 - z, 6)
    assert len(out) == 6 and all(-1e-6 <= d <= 0.2 + 1e-6 for d in out.values()), out
    assert len(set(out.values())) >= 2, 'the posts all stand by the same amount: %s' % out


def test_a_lid_point_on_an_open_side_is_at_least_a_fifth_inside_its_cell_and_a_wall_one_cell_thick_keeps_a_lid_a_fifth_wide():
    fm, is_wall = block(2, 8, 3, 3)      # one cell thick
    t, (made, meshes, grid) = build(fm, is_wall)
    y = grid['n'] * grid['bh']
    pts = _lid_pts(made, y)
    for x, _, z in pts:
        assert 1.5 - 1e-6 <= x <= 8.5 + 1e-6 and 2.5 - 1e-6 <= z <= 3.5 + 1e-6, 'a lid point outside its cell'
    for x, _, z in pts:
        if abs(z - 3) > 0.3 + 1e-6:
            raise AssertionError('a lid point %s is less than 0.2 inside the cell edge' % ((x, z),))
    assert max(z for _, _, z in pts) - min(z for _, _, z in pts) >= 0.2 - 1e-6, 'the lid is narrower than a fifth of a tile'
    # a block: every lid point is a fifth inside the block's outline
    fm, is_wall = block(2, 6, 2, 6)
    t, (made, meshes, grid) = build(fm, is_wall)
    for x, _, z in _lid_pts(made, grid['n'] * grid['bh']):
        assert min(x - 1.5, 6.5 - x, z - 1.5, 6.5 - z) >= 0.2 - 1e-6, (x, z)


def test_on_a_straight_run_the_lid_row_stands_forty_hundredths_inside_the_foot_row_on_average():
    fm, is_wall = block(2, 13, 2, 4, size=16)
    t, (made, meshes, grid) = build(fm, is_wall)
    y = grid['n'] * grid['bh']
    foot = {k: p[2] for p in _verts(meshes) for k in range(3, 14) if abs(p[0] - (k - .5)) < 1e-6 and abs(p[1]) < 1e-6 and 1.3 - 1e-6 <= p[2] <= 1.5 + 1e-6}
    lid = {k: z for x, _, z in _lid_pts(made, y) for k in range(3, 14) if abs(x - (k - .5)) < 1e-6 and 1.5 - 1e-6 <= z <= 2.0}
    assert len(foot) == 11 and len(lid) == 11
    diff = sum(lid.values()) / 11 - sum(foot.values()) / 11
    assert abs(diff - 0.40) <= 0.05, diff


def test_an_outer_corners_foot_is_cut_in_four_steps_and_never_ends_on_the_squares_corner():
    fm, is_wall = block(2, 6, 2, 6)
    t, (made, meshes, grid) = build(fm, is_wall)
    corner = (1.5, 1.5)
    foot = [(p[0], p[2]) for p in _verts(meshes) if abs(p[1]) < 1e-6]
    X = (corner[0] - 0.2, corner[1] - 0.2)      # the foot row's point at an outer corner (0.2 outside both sides)
    near = sorted(math.dist(p, X) for p in foot if math.dist(p, X) <= 0.45)
    assert len(near) >= 4, near
    assert near[0] >= 0.10 - 1e-6, 'a foot vertex within 0.10 of the post point: %s' % near[:3]
    assert min(math.dist(p, corner) for p in foot) >= 0.04, 'a foot vertex on the corner of the square'
    # the round of the foot ends 0.05 outside the square: its nearest point to the square's corner
    assert 0.04 <= min(math.dist(p, corner) for p in foot) <= 0.30


def test_inner_joints_stand_within_eight_hundredths_of_their_level_and_not_all_on_it():
    fm, is_wall = block(2, 10, 2, 4)
    t, (made, meshes, grid) = build(fm, is_wall)
    bh = grid['bh']
    ys = {}
    for x, y, z in _verts(meshes):
        for k in range(3, 11):
            if abs(x - (k - .5)) < 1e-6 and 1.3 <= z <= 1.65 and abs(y - bh) <= 0.0801:
                ys[k] = round(y - bh, 6)
    assert len(ys) == 8 and all(abs(d) <= 0.08 + 1e-6 for d in ys.values()), ys
    assert len(set(ys.values())) >= 2, 'all the joints stand on the grid level: %s' % ys


def test_the_side_picture_faces_down_almost_nowhere_and_every_lip_quad_is_a_bevel_twelve_hundredths_high():
    fm, is_wall = block(2, 8, 2, 6)
    t, (made, meshes, grid) = build(fm, is_wall)
    _lips_are_bevels(made)
    ls = {(x, z) for x in range(1, 6) for z in range(1, 3)} | {(x, z) for x in range(1, 3) for z in range(3, 7)}
    _lips_are_bevels(build(dict(tiles=['.' * 8 for _ in range(8)]), lambda x, z: (x, z) in ls)[1][0])      # an L: inner and outer corners
    _lips_are_bevels(build(dict(tiles=['.' * 11 for _ in range(7)]), lambda x, z: (x, z) in {(x, z) for x in range(2, 8) for z in (2, 4)})[1][0])      # a way one cell wide
    area = down = 0.0
    for ts in meshes.values():
        for verts, _ in ts:
            n, a = cliff_mesh._normal(verts)
            area += a
            if n[1] < -0.5:
                down += a
    assert down / area < 0.01, down / area


def _lips_are_bevels(made):
    lips = [q for q in made['top'] if len({round(p[1], 6) for p in q}) > 1]
    assert lips
    for q in lips:
        assert abs(max(p[1] for p in q) - min(p[1] for p in q) - 0.12) < 1e-6
        a, b, c = q[0], q[1], q[2]
        ux, uy, uz, vx, vy, vz = b[0] - a[0], b[1] - a[1], b[2] - a[2], c[0] - a[0], c[1] - a[1], c[2] - a[2]
        nx, ny, nz = uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx
        ln = math.sqrt(nx * nx + ny * ny + nz * nz)
        # every quad, corners too: under FLOOR_NORMAL (0.65) write_faces would write it as a wall face and its picture would smear
        assert ny / ln >= 0.65, 'a lip quad with normal y %.2f at %s' % (ny / ln, (round(a[0], 2), round(a[2], 2)))


def test_a_post_between_two_lid_heights_stands_on_the_cell_plane_at_every_row():
    fm, is_wall, cells = island()
    bh = 2.9 / 3
    ground = lambda x, z: bh if (math.floor(x + .5), math.floor(z + .5)) == (2, 2) else 0.0
    t, (made, meshes, grid) = build(fm, is_wall, ground)
    # the corners of the higher cell (2, 2): (1.5, 2.5) has three sides of two heights: nothing on its vertical line leaves the plane x = 1.5 or z = 2.5 line's cross
    on = [p for p in _verts(meshes) if abs(p[2] - 2.5) < 1e-6 and 1.35 < p[0] < 1.55]
    assert on and all(abs(p[0] - 1.5) < 1e-6 for p in on), sorted(on)
    # the posts the step touches stand plain: the foot of the higher side's end is on the cell edge
    foot = [p for p in _verts(meshes) if abs(p[1]) < 1e-6 and abs(p[2] - 2.5) < 1e-6 and p[0] < 1.6]
    assert foot and all(abs(p[0] - 1.5) < 1e-6 for p in foot)


def test_a_way_in_beside_a_post_keeps_the_sides_flat_at_every_row():
    fm, is_wall, cells = island(n=9, wall=range(2, 7))
    plain = {(2, z, (-1, 0)) for z in (4,)}      # the cell the side (2, 4, west) faces is a way in
    t = cliff_mesh.band_templates(donor())
    made, meshes, grid = cliff_mesh.mesh_faces(fm, lambda x, z: 0.0, LOOKS, is_wall, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs, plain=plain)
    # its two ends: the grid corners (1.5, 3.5) and (1.5, 4.5): every vertex of the side on the lines z = 3.5 and z = 4.5 is on the plane x = 1.5, whatever the row
    ends = [p for p in _verts(meshes) if (abs(p[2] - 3.5) < 1e-6 or abs(p[2] - 4.5) < 1e-6) and p[0] < 1.8]
    assert ends and all(abs(p[0] - 1.5) < 1e-6 for p in ends), sorted(ends)[:4]
    # and closure: the same map without the way-in is closed too
    tris = [verts for ts in meshes.values() for verts, _ in ts] + [[q[0], q[1], q[2]] for q in made['top']] + [[q[0], q[2], q[3]] for q in made['top']]
    es, pts = _edges(tris)
    count = {}
    for a, b in _split(es, pts):
        count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    assert [e for e, k in count.items() if k == 1 and not all(abs(p[1]) < 1e-6 for p in e)] == []


def test_in_a_way_one_cell_wide_no_wall_vertex_is_more_than_a_tenth_inside_the_walked_cells():
    cells = {(x, z) for x in range(2, 8) for z in (2, 4)}      # two walls, one cell thick, and the walked cells (2..7, 3) between them
    fm = dict(tiles=['.' * 11 for _ in range(7)])
    t, (made, meshes, grid) = build(fm, lambda x, z: (x, z) in cells)
    inside = [p for p in _verts(meshes) if 1.5 < p[0] < 7.5 and 2.5 + 0.10 + 1e-6 < p[2] < 3.5 - 0.10 - 1e-6]
    assert inside == [], 'wall vertices well inside the way: %s' % sorted(inside)[:4]
    # and the walls are closed and the corridor does not change the foot's stand-off elsewhere: the outer faces of the same walls stand 0.0 to 0.2 outside
    tris = [verts for ts in meshes.values() for verts, _ in ts] + [[q[0], q[1], q[2]] for q in made['top']] + [[q[0], q[2], q[3]] for q in made['top']]
    es, pts = _edges(tris)
    count = {}
    for a, b in _split(es, pts):
        count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    assert [e for e, k in count.items() if k == 1 and not all(abs(p[1]) < 1e-6 for p in e)] == []
    foot_out = [1.5 - p[2] for p in _verts(meshes) if abs(p[1]) < 1e-6 and abs(p[0] - 4.5) < 1e-6 and p[2] < 1.5]
    assert foot_out and all(-1e-6 <= d <= 0.2 + 1e-6 for d in foot_out)


def _kit_donor_path():
    import pytest
    path = next((p for p in KIT_DONOR if p and os.path.exists(p)), None)
    if path is None:
        pytest.skip('the kit donor glb is not here')
    return path


def test_with_the_kits_real_donor_the_walls_close_at_every_seam_corner_and_step_and_the_picture_is_not_squeezed():
    """The real donor's pieces differ from one variant to the next, so two sides that meet in one plane must share their outline exactly (no hairline cracks that sparkle)."""
    t = cliff_mesh.band_templates(stand_in.glb_faces(_kit_donor_path(), detail=True))
    cells = {(x, z) for x in range(1, 7) for z in range(1, 3)} | {(x, z) for x in range(1, 3) for z in range(3, 8)} | {(x, z) for x in range(8, 10) for z in range(1, 3)}
    fm = dict(tiles=['.' * 12 for _ in range(10)])
    bh = 2.55 / 3
    ground = lambda x, z: bh if (math.floor(x + .5), math.floor(z + .5)) == (3, 1) else 0.0      # one cell a band higher: a step
    looks = dict(floor='f', wall='m', top='t', wall_height=2.55)
    made, meshes, grid = cliff_mesh.mesh_faces(fm, ground, looks, lambda x, z: (x, z) in cells, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs)
    tris = [verts for ts in meshes.values() for verts, _ in ts] + [[q[0], q[1], q[2]] for q in made['top']] + [[q[0], q[2], q[3]] for q in made['top']]
    es, pts = _edges(tris)
    count = {}
    for a, b in _split(es, pts):
        count[frozenset((a, b))] = count.get(frozenset((a, b)), 0) + 1
    wide = [e for e, k in count.items() if k == 1 and not all(abs(p[1]) < 1e-6 for p in e) and math.dist(*e) > 0.001]
    assert wide == [], '%d open edges wider than 0.001, the first %s' % (len(wide), sorted(wide[0]) if wide else '')
    # the picture per tile: no face squeezed to a line, and the picture runs about 1 along the height and 0.5 along the side
    ratios = []
    for ts in meshes.values():
        for verts, uv in ts:
            a = cliff_mesh._normal(verts)[1]
            if a > 1e-9:
                ratios.append(abs((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1])) / 2 / a)
    assert min(ratios) >= 0.05, min(ratios)


def _lowest_y(meshes, near):
    """The lowest vertex of the wall pieces whose middle lies in `near(x, z)`."""
    ys = [v[1] for tris in meshes.values() for tri, _ in tris if near(*(sum(v[i] for v in tri) / 3 for i in (0, 2))) for v in tri]
    return min(ys)


def test_a_wall_side_beside_water_goes_down_to_the_bed_and_a_side_beside_land_is_unchanged():
    """BUG-6660a320: the made cliff stood from the land datum 0.0 with the sea 0.5 under it and sky between; beside water its side starts under the bed."""
    fm, is_wall, cells = island()
    fm['tiles'] = [''.join('W' if x == 1 else '.' for x in range(7)) for z in range(7)]      # column x = 1 is water: the wall's west side faces it
    t = cliff_mesh.band_templates(donor())
    run = lambda **kw: cliff_mesh.mesh_faces(fm, lambda x, z: 0.0, LOOKS, is_wall, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs, **kw)
    base_made, base, grid = run()
    made, meshes, grid2 = run(water=lambda x, z: fm['tiles'][z][x] == 'W', bed=-0.8)
    west = lambda x, z: x < 2.0
    other = lambda x, z: x > 3.2      # east of the corner posts, where the west side's longer range makes the posts plain (the neighbours' ends move)
    assert _lowest_y(base, west) >= -1e-6
    assert _lowest_y(meshes, west) <= -0.8
    assert _lowest_y(meshes, west) > -0.8 - 2 * grid2['bh']
    # beside land: the same triangles
    assert _lowest_y(meshes, other) == _lowest_y(base, other)
    assert sorted(map(str, [tri for tris in base.values() for tri, _ in tris if other(*(sum(v[i] for v in tri) / 3 for i in (0, 2)))])) == \
        sorted(map(str, [tri for tris in meshes.values() for tri, _ in tris if other(*(sum(v[i] for v in tri) / 3 for i in (0, 2)))]))
    # the lids and every height the grid gives are as before
    levels = lambda m_: {round(v[1], 6) for q in m_['top'] for v in q}
    assert levels(made) == levels(base_made) and grid2['n'] == grid['n']


def test_a_wall_side_at_the_maps_sea_edge_goes_down_to_the_bed_too():
    """one-island-bank: a rock cell on the map's last row had NO south side at all (nothing stood past the edge to face), so the island's rock was a hollow lid over the sea there and its
    foot stood 0.5 over the water beside it. A side at the map's edge where the sea goes on (`outside`) is a side beside water: it stands down to the bed."""
    fm = dict(tiles=['.' * 7 for _ in range(7)])
    cells = {(x, z) for x in range(2, 5) for z in range(4, 7)}
    t = cliff_mesh.band_templates(donor())
    run = lambda **kw: cliff_mesh.mesh_faces(fm, lambda x, z: 0.0, LOOKS, lambda x, z: (x, z) in cells, t, made_faces=stand_in.made_faces, wall_runs=stand_in.wall_runs, **kw)
    south = lambda x, z: z > 6.4 and 2.5 < x < 4.5
    _, base, _ = run(water=lambda x, z: False, bed=-0.8)
    _, edge, grid = run(water=lambda x, z: False, bed=-0.8, outside=lambda x, z: True)
    assert _lowest_y(base, south) >= -1e-6
    assert _lowest_y(edge, south) <= -0.8 and _lowest_y(edge, south) > -0.8 - 2 * grid['bh']
    assert _lowest_y(edge, lambda x, z: z < 4.0) == _lowest_y(base, lambda x, z: z < 4.0)


def test_the_lids_edge_runs_straight_along_a_side_and_does_not_wander_by_the_post():
    """BUG-48d7ae15 (Navel Rock): the grass at the top of the walls ended in jagged points: every grid corner's post took its own offset for the lid row."""
    posts = [dict(plain=False, key=(k, 3), kind=kind, narrow=False) for k in range(12) for kind in ('straight', 'outer', 'inner')]
    assert {cliff_mesh._row_offset(p, 0, 2, 'lid') for p in posts} == {cliff_mesh.LID_IN}
    assert {cliff_mesh._row_offset(p, 0, 2, 'lip') for p in posts} == {cliff_mesh.LID_IN - cliff_mesh.LIP}


def test_a_gateways_jambs_stand_plain_and_no_other_side():
    """BUG-48d7ae15: the passage through Navel Rock's one-thick wall: the two faces that look at each other over it are flat; a thick rock's and a wide way's are not."""
    rows = ['.......', '.......', 'XX...XX', '.......', 'XXX.XXX', 'XXX.XXX', 'X.....X', '.......']
    wall = lambda x, z: rows[z][x] == 'X'
    got = cliff_mesh.gateway_jambs(7, 8, wall)
    assert got == {(1, 2, (1, 0)), (5, 2, (-1, 0))}, got
    assert cliff_mesh.gateway_jambs(7, 8, lambda x, z: x in (0, 6) and z == 1) == set(), 'five cells wide is no gateway'


def test_an_outer_corner_keeps_the_grass_bevel_so_the_rock_never_notches_the_wall_top():
    """navel-rock-exterior-133 (BUG-48d7ae15): over an outer corner's rounding the lip row was the lid row, so the rock ran up to the top there and cut a dark
    spike into the grass edge. Every lip quad keeps two corners on the lid and two a bevel below, at outer corners too."""
    fm, is_wall = block(2, 8, 2, 6)
    t, (made, meshes, grid) = build(fm, is_wall)
    top = max(p[1] for q in made['top'] for p in q)
    lips = [q for q in made['top'] if len({round(p[1], 6) for p in q}) > 1]
    assert not [q for q in lips if sum(abs(p[1] - top) < 1e-6 for p in q) != 2], 'a lip quad that falls away to nothing'
    assert max(p[1] for ts in meshes.values() for verts, _ in ts for p in verts) <= top - cliff_mesh.LIP + 1e-6, 'rock stands up into the grass edge'
    _lips_are_bevels(made)


def test_a_gateways_jambs_keep_the_grass_bevel_too_and_their_faces_stay_on_the_wall_plane():
    """navel-rock-exterior-133: the four notches were the gateway's jamb corners, which stand plain: the lid drew no bevel there. The lid steps in by the
    bevel's depth, so the face stays on the plane and the grass edge runs on."""
    rows = ['.......', '.......', 'XX...XX', '.......', '.......']
    fm = dict(tiles=['.' * 7 for _ in rows])
    t, (made, meshes, grid) = build(fm, lambda x, z: rows[z][x] == 'X')
    assert cliff_mesh.gateway_jambs(7, 5, lambda x, z: rows[z][x] == 'X'), 'the two faces over the gap are jambs'
    top = max(p[1] for q in made['top'] for p in q)
    assert max(p[1] for p in _verts(meshes)) <= top - cliff_mesh.LIP + 1e-6, 'rock stands up into the grass edge'
    _lips_are_bevels(made)
    ends = [p for p in _verts(meshes) if min(abs(p[2] - 1.5), abs(p[2] - 2.5)) < 1e-6 and 1.3 < p[0] < 1.8]
    assert ends and all(abs(p[0] - 1.5) < 1e-6 for p in ends), 'the jamb corners stay on the wall plane: %s' % sorted(ends)[:4]
