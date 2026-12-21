"""holes-paving (BUG: Pewter's museum steps wore the game's grass with three brown slits): a sample that a model's own up-facing ground surface
(ground, paving, outdoor rock: what terrain.heightmap is made of) already covers at the height the game walks on there is no hole: the model's
surface stays, the game lays no grass and no terrace face over it. A surface that is not ground (a roof, a prop's top), one that faces down or
is upright, and one that stands off the walking height by more than STAND_TOL, do not count. The models are built in the mesh form
gf2glb.decode_vertices reads (as test_cave_up_facing_ground does)."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ground_cut  # noqa: E402
import terrain  # noqa: E402

PAVING = 'tile01_03_area03'
GRASS = 'greenblend01_com'
ROOF = 'roof02_01_area03'
RES = 4
ROOT = (0.0, 0.0, 1.0)


def model(quads):
    """quads: [(material, x0, x1, y at x0, y at x1, faces up)] over z -0.5..0.5 (one cell tall); each is two triangles."""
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


def stood(quads, walk, offset=0.0, **kw):
    """The covered grid of a model over 3 cells x 1: `walk` is the game's height at sample column i (the grid is the same on its 4 rows)."""
    grid = [[walk(i) for i in range(3 * RES)] for _ in range(RES)]
    return terrain.stood_on(model(quads), ROOT, 3, 1, RES, grid, offset, **kw)


def column(cov, i):
    return [row[i] for row in cov]


def test_paving_at_the_walking_height_covers_its_samples():
    cov = stood([(PAVING, -0.5, 2.5, 1.0, 1.0, True)], lambda i: 1.0)
    assert all(all(row) for row in cov)


def test_the_map_offset_is_the_difference_between_the_model_and_the_game():
    quads = [(PAVING, -0.5, 2.5, 1.0, 1.0, True)]
    assert all(all(r) for r in stood(quads, lambda i: 6.374, offset=5.374))
    assert not any(any(r) for r in stood(quads, lambda i: 6.374, offset=0.0))


def test_stone_steps_the_game_levelled_by_a_hair_stay_covered():
    # the museum's steps: three paving treads 0.15 apart, the game's height a hair (0.015) off each, as Pewter's levelled grid is
    quads = [(PAVING, -0.5, 0.5, 1.5, 1.5, True), (PAVING, 0.5, 1.5, 1.35, 1.35, True), (PAVING, 1.5, 2.5, 1.2, 1.2, True)]
    cov = stood(quads, lambda i: (1.515, 1.365, 1.215)[i // RES])
    assert all(all(r) for r in cov)


def test_a_surface_off_the_walking_height_by_more_than_the_tolerance_does_not_cover():
    quads = [(PAVING, -0.5, 2.5, 1.0, 1.0, True)]
    cov = stood(quads, lambda i: 1.0 if i < RES else 1.0 + 2 * terrain.STAND_TOL)
    assert all(column(cov, 0)) and not any(column(cov, RES))


def test_a_roof_a_down_facing_face_and_an_upright_one_do_not_cover():
    flat = lambda i: 1.0
    assert not any(any(r) for r in stood([(ROOF, -0.5, 2.5, 1.0, 1.0, True)], flat)), "a roof is not ground"
    assert not any(any(r) for r in stood([(PAVING, -0.5, 2.5, 1.0, 1.0, False)], flat)), "faces down"
    assert not any(any(r) for r in stood([(PAVING, 1.0, 1.01, 0.0, 2.0, True)], flat)), "upright (a riser)"


def test_route4_ground_a_lawn_covers_only_where_the_game_draws_grass_too():
    # route4-ground (BUG-566bf2ad; Route 4 (9,10), Route 3 (74,3)): FireRed's cell decides the picture (D-1007). The game draws soil over a path cell (and a little
    # beyond, ground_pictures.json): a lawn standing there at the walking height covered the sample, so the game's dirt was not drawn and the lawn showed as flat lime
    # sheets on the path. A lawn over a grass cell still covers (the half below); over a path cell it does not; paving covers over either.
    tiles = ['.p.']      # one path cell (x 1) in the model's one row
    import ground_pictures
    soil = lambda x, z: ground_pictures.path_weight(tiles, x, z)
    flat = lambda i: 1.0
    cov = stood([(GRASS, -0.5, 2.5, 1.0, 1.0, True)], flat, soil=soil)
    col = lambda i: all(cov[j][i] for j in range(RES))
    assert col(0) and col(RES * 3 - 1), 'the lawn over the grass cells at either end covers'
    assert not any(cov[j][RES * 1 + 1] for j in range(RES)) and not any(cov[j][RES * 1 + 2] for j in range(RES)), 'the lawn over the path cell covers nothing'
    paved = stood([(PAVING, -0.5, 2.5, 1.0, 1.0, True)], flat, soil=soil)
    assert all(all(r) for r in paved), 'paving covers over a path cell too'


def test_grass_and_a_slope_the_game_follows_cover_too():
    ramp = [(GRASS, -0.5, 2.5, 1.0, 1.6, True)]
    walk = lambda i: 1.0 + 0.2 * ((i + 0.5) / RES)      # the sample at x = (i + 0.5)/RES - 0.5: y = 1.0 + 0.2 * (x + 0.5)
    cov = stood(ramp, walk)
    assert all(all(r) for r in cov)


def test_covered_samples_are_taken_out_of_the_mark_and_no_other():
    mark = [[True, True, False, True], [True, False, False, True]]
    cov = [[True, False, False, False], [False, False, True, True]]
    out = ground_cut.keep_covered(mark, cov)
    assert out == [[False, True, False, True], [True, False, False, False]]
    assert out is not mark and mark == [[True, True, False, True], [True, False, False, True]]


def test_one_drawer_a_sample_a_walk_hole_the_model_stands_on_is_no_hole_and_the_others_cut_the_model():
    """HOLE-STRIP-1221 rule 2 (test 7): rule W's walk holes. One the model's own ground stands on at the walking height (`covered`) is no hole; one it does not
    (a quad 0.3 off the grid) stays a hole and joins the cut mark, so the model's quad is not written there. Fails without ground_cut.one_drawer."""
    mark = [[False] * 4 for _ in range(2)]
    covered = [[True, False, False, False], [False, False, False, False]]
    left, cut = ground_cut.one_drawer({(0, 0), (1, 0), (2, 1)}, covered, mark)
    assert left == {(1, 0), (2, 1)}      # (0, 0) is covered: no hole
    assert cut == [[False, True, False, False], [False, False, True, False]], cut      # the others are cut out of the model's ground
    assert mark == [[False] * 4 for _ in range(2)], 'a copy'
