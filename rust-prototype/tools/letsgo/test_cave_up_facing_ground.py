"""BUG-34d07d06: a crack in a cave's floor (Seafoam B2F's cliff edge at (33, 5), Cerulean Cave 1F's at (33, 1)): between the floor and the rock top,
a band of rock faces too steep for MC-2's floor and narrower than one sample left one column of hole samples, drawn as a black sliver. A run of hole
samples thinner than one sample (terrain.crack_samples) on a cell one walks on takes the highest up-facing rock face over it as its ground, at that
face's own height (terrain.heightmap's `walkable`); an opening (a ladder's, a tile across) stays a hole.
The models are built in the mesh form gf2glb.decode_vertices reads, so the real decode and cover run; the last test reads your own Let's Go files."""
import os
import struct
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import terrain  # noqa: E402

GROUND = 'greenblend01_com'
ROCK = 'cliff001_01_r020d01_grd002_01'
WATER = 'water001r004d01'
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


def model(quads):
    """quads: [(material name, x0, x1, y at x0, y at x1, faces up)] over z -0.5..0.5; each is two triangles. No vertex normals: no rock face
    is MC-2's floor, as the crack's are not."""
    pts, polys, mats = [], [], []
    for k, (name, x0, x1, y0, y1, up) in enumerate(quads):
        base = len(pts)
        pts += [(x0, y0, -0.5), (x0, y0, 0.5), (x1, y1, -0.5), (x1, y1, 0.5)]
        f = [0, 1, 2, 2, 1, 3] if up else [0, 2, 1, 2, 3, 1]
        polys.append(dict(material=k, faces=[base + i for i in f]))
        mats.append(dict(name=name))
    data = b''.join(struct.pack('<3f', *p) for p in pts)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data, polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=mats, bones=[dict(name='x', parent=-1)])


def walk_first_two(x, z):
    return x in (0, 1)


def floor_with_a_gap(x0, x1, face):
    """A floor of three cells at height 1 with a gap from x0 to x1 (the samples are at x = -0.375, -0.125, ... a quarter apart), and `face`
    (material, y at x0, y at x1, faces up) over the gap."""
    name, y0, y1, up = face
    return model([(GROUND, -0.5, x0, 1.0, 1.0, True), (GROUND, x1, 2.5, 1.0, 1.0, True), (name, x0, x1, y0, y1, up)])


def column(grid, i):
    return [grid[j][i] for j in range(4)]


def heights(face, walkable=walk_first_two, gap=(0.55, 0.7)):
    return terrain.heightmap(floor_with_a_gap(gap[0], gap[1], face), (0.0, 0.0, 1.0), 3, 1, holes=True, cave=True, walkable=walkable)


def test_a_crack_thinner_than_a_sample_takes_the_up_facing_rock_face_at_its_own_height():
    res, grid, holes = heights((ROCK, 0.9, 0.6, True))
    assert not any(column(holes, 4))      # the sample at x 0.625, in cell 1
    assert column(grid, 4) == pytest.approx([0.9 - 0.3 * (0.625 - 0.55) / 0.15] * 4, abs=1e-3)      # the face's own height there, not a copy


def test_without_the_cells_one_walks_on_the_crack_stays_a_hole():
    res, grid, holes = terrain.heightmap(floor_with_a_gap(0.55, 0.7, (ROCK, 0.9, 0.6, True)), (0.0, 0.0, 1.0), 3, 1, holes=True, cave=True)
    assert all(column(holes, 4))


def test_a_crack_on_a_cell_one_does_not_walk_on_stays_a_hole():
    res, grid, holes = heights((ROCK, 0.9, 0.6, True), walkable=lambda x, z: x == 0)
    assert all(column(holes, 4))


def test_a_downward_face_is_no_ground():
    res, grid, holes = heights((ROCK, 0.9, 0.6, False))
    assert all(column(holes, 4))


def test_a_face_that_is_not_rock_is_no_ground():
    res, grid, holes = heights((WATER, 0.9, 0.6, True))
    assert all(column(holes, 4))


def test_an_opening_two_samples_across_stays_a_hole_whatever_face_is_in_it():
    """A ladder's opening: its floor is an up-facing rock face a tile down (Seafoam B2F (8, 16)); the game's fill and the ladder rules keep it."""
    res, grid, holes = heights((ROCK, 0.0, 0.0, True), gap=(0.55, 0.95))
    assert all(column(holes, 4)) and all(column(holes, 5))


def test_a_sample_a_ground_triangle_covers_keeps_its_height():
    m = model([(GROUND, -0.5, 2.5, 1.0, 1.0, True), (ROCK, 0.5, 1.5, 1.5, 1.5, True)])
    res, grid, holes = terrain.heightmap(m, (0.0, 0.0, 1.0), 3, 1, holes=True, cave=True, walkable=walk_first_two)
    assert {grid[j][i] for j in range(4) for i in range(12)} == {1.0} and not any(any(r) for r in holes)


def test_crack_samples_are_the_runs_with_no_square_of_four():
    holes = [[False] * 8 for _ in range(4)]
    for j in range(4):
        holes[j][1] = True                 # a crack: one column
    for j in (1, 2):
        holes[j][4] = holes[j][5] = True   # an opening: a square of four
    assert terrain.crack_samples(holes, 4, lambda x, z: True) == {(1, j) for j in range(4)}
    assert terrain.crack_samples(holes, 4, lambda x, z: x == 1) == set()      # the crack's cell is no cell one walks on


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
@pytest.mark.parametrize('mid, cell, opening', [('seafoam_islands_b2f', (33, 5), (8, 16)), ('cerulean_cave_1f', (33, 1), None)])
def test_the_cliff_edge_cracks_of_seafoam_b2f_and_cerulean_cave_1f_are_ground(mid, cell, opening):
    import tempfile
    import area_rules
    import import_letsgo_field as imp
    fm = imp.world()[mid]
    row = imp.plan()[mid][0]
    assert row['cave']
    root = (row['root'][0], row['root'][1], imp.SCALE)
    rec = imp.Models(ROMFS, tempfile.mkdtemp()).get(row['area'], row['model'], root)
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    x, z = cell
    assert area_rules.walkable(fm, x, z)
    res, _, before = terrain.heightmap(rec['m'], root, w, h, holes=True, cave=True)
    res, grid, after = terrain.heightmap(rec['m'], root, w, h, holes=True, cave=True, walkable=lambda cx, cz: area_rules.walkable(fm, cx, cz))
    was = [(z * res + q, x * res + p) for q in range(res) for p in range(res) if before[z * res + q][x * res + p]]
    assert len(was) == 3, was       # the crack, one sample wide, as the triangle dump found it
    assert not any(after[j][i] for j, i in was)
    assert sorted(round(grid[j][i], 2) for j, i in was) == pytest.approx([0.75, 0.82, 0.94], abs=0.02)      # the faces' own heights, not copies
    if opening:
        ox, oz = opening
        assert all(after[oz * res + q][ox * res + p] for q in range(res) for p in range(res)), "a ladder's opening stays a hole"
