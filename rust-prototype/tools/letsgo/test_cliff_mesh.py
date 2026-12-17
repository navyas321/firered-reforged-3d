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
                rows = [(y0, 0.0), (y0 + .5, 0.08 + .02 * (cz % 3)), (y0 + 1.0, 0.0)]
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
            es.append((k[i], k[(i + 1) % 3]))
            pts[k[i]] = 1
    return es, list(pts)


def _split(es, pts):
    out = []
    for a, b in es:
        on = []
        for p in pts:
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
    ys = [p[1] for tris in meshes.values() for verts, _ in tris for p in verts]
    assert abs(max(ys) - 2.9) < 1e-6 and abs(min(ys)) < 1e-6
    lid = {round(q[1], 6) for quad in made['top'] for q in quad}
    assert lid == {round(grid['n'] * grid['bh'], 6)}
    # a joint is where one band's pieces end and the next's begin: every cell's sides have the same joints
    joints = set()
    for tris in meshes.values():
        for verts, _ in tris:
            for p in verts:
                k = p[1] / grid['bh']
                if abs(k - round(k)) < 1e-6:
                    joints.add(round(k))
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
