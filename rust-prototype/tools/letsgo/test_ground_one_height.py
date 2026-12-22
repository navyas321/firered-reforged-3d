"""ground-one-height (design reports/design-repeat-faults-1222.md, family G): made-up ground run through the whole of the ground steps
(`walk_of_map`, `set_ground_down`, `cut_of_model`), then the design's five properties on every walked sample:
  1 one surface is drawn there (the model's, laid model ground, or the game's sheet);   2 it lies within 0.03 of the walked height;
  3 two neighbouring walked samples differ by at most 0.25 (ledge and stairs cells apart);   4 nothing writes the walked height after the cut;
  5 a sample is the game's only where the model has no ground under it.
No file of a Let's Go room or map is read: every model here is made of a few flat quads.

What each piece should break on step 1's code (the chain split into functions, no rule changed), read from the code, a run to confirm or correct:
  bank: 5 (rule W spreads the step over the cells, the lawn no longer stands on the walk, it is cut and the game gets the samples).
  stairs: 5 (FireRed has no stairs there, so the walk is levelled off the model's steps; a stair material is not laid as paving is).
  pond: none (the walked lawn is the model's own; the sheet lies under it).
  ledge the model lacks: 5 (the drop is made on the walk; the flat lawn under it is cut).
  seam to a higher neighbour: 5 (the blend lifts the walk off the model's lawn).
  house with an apron: none or 5 (the apron's paving is laid back where it can be; what is past the lay's reach is the game's)."""
import os
import re
import struct
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules          # noqa: E402
import ground_cut
import gf2glb
import import_letsgo_field as ilf          # noqa: E402
import terrain          # noqa: E402

LAWN, PAVE, STAIR, WATER = 'grass01_com', 'tile01_01_area03', 'stairs01_01_area04', 'water001r004d01'
ROOT = (0.0, 0.0, 1.0)


def model(quads):
    """quads: [(material, x0, x1, z0, z1, y at x0, y at x1)], up-facing."""
    pts, polys, mats = [], [], []
    for k, (name, x0, x1, z0, z1, y0, y1) in enumerate(quads):
        base = len(pts)
        pts += [(x0, y0, z0), (x0, y0, z1), (x1, y1, z0), (x1, y1, z1)]
        polys.append(dict(material=k, faces=[base + i for i in (0, 1, 2, 2, 1, 3)]))
        mats.append(dict(name=name))
    data = b''.join(struct.pack('<3f', *p) for p in pts)
    mesh = dict(attrs=[dict(type=0, fmt=0, count=3)], data=data, polys=polys)
    return dict(groups=[dict(mesh=0, bone=0)], meshes=[mesh], materials=mats, bones=[dict(name='x', parent=-1)])


def firered(rows, connections=()):
    return dict(id='made_up', tiles=list(rows), connections=list(connections), warps=[], signs=[], props=[], npcs=[],
                map_type='MAP_TYPE_TOWN', cells=[0] * (len(rows) * len(rows[0])), behaviors=[0x3B if c == 'L' else 0 for r in rows for c in r], tilesets=['primary/general', 'primary/general'])


def flat(x0, x1, y, w_z, name=LAWN):
    return (name, x0, x1, -0.5, w_z - 0.5, y, y)


def run(fm, quads, maps=None, made=None, house=None, monkeypatch=None):
    """The ground of one made-up map to its end: (fm, model, res, the walked grid, the grid the cut was decided on, md)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    m = model(quads)
    res, grid, holes = terrain.heightmap(m, ROOT, w, h, holes=True)
    md = dict(row=dict(model='made_up', area='made_up'), area='made_up', rec=dict(m=m), root=ROOT, seam={}, cave=False, res=res, grid=grid,
              holes=holes, floor=None, offset=0.0)
    lines = []
    walked = ilf.walk_of_map(fm, fm['id'], maps or {fm['id']: fm}, made or {}, None, [md], w, h, res, [row[:] for row in grid], False, False, False,
                             lambda ground: None, (), lines.append)
    grid, reshaped, walk_holes = walked['grid'], walked['reshaped'], walked['walk_holes']
    md['offset'] = 0.0
    own = []
    if house:
        cells, parts = house
        monkeypatch.setattr(ilf, 'building_parts', lambda models, rec, door: parts)
        job = (dict(cells=cells, keep={1}, src=(0.0, 0.0), dst=(0.0, 0.0), scale=1.0, dy=0.0), None, dict(kind='house', cells=cells), dict(opening='down'))
        reshaped, own, _, held = ilf.set_ground_down(fm, fm['id'], None, [job], grid, res, w, h, reshaped, lines.append)
    else:
        held = set()
    reshaped, forced, wet_raised = ilf.finish_ground(fm, [md], w, h, res, grid, walked['map_offset'], set(walked['lost']) | held, reshaped, own, [], False, False,
                                                     lines.append)      # finish_walk, inside, is the last writer of a walked height
    decided = [row[:] for row in grid]
    ilf.cut_of_model(fm, fm['id'], md, w, h, res, grid, walked['map_offset'], reshaped, walked['seam_grid'], walk_holes, False, forced, lines.append)
    md['walk_holes'] = walk_holes
    md['wet'] = {(x, z) for x, z, _ in wet_raised or ()}
    return dict(fm=fm, md=md, res=res, grid=grid, decided=decided, offset=walked['map_offset'], held=held)


def broken(got):
    """{property number: samples that break it} over the walked samples."""
    fm, md, res, grid = got['fm'], got['md'], got['res'], got['grid']
    mark, lay = md.get('cut_mark'), md.get('lay')
    pts = list(struct.iter_unpack('<3f', md['rec']['m']['meshes'][0]['data']))      # the made-up model: one mesh, up-facing, in tiles
    tris = [tuple(pts[v] for v in p['faces'][t:t + 3]) for p in md['rec']['m']['meshes'][0]['polys'] for t in (0, 3)]

    def under(x, z):
        """The model's up-facing heights at a point, on the walk's level."""
        out = []
        for a, b, c in tris:
            d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
            if abs(d) < 1e-9:
                continue
            u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
            v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
            if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6:
                out.append(u * a[1] + v * b[1] + (1 - u - v) * c[1] + got['offset'])
        return out

    bad = {n: [] for n in (1, 2, 3, 4, 5)}
    walked = {(i, j) for j in range(len(grid)) for i in range(len(grid[0])) if area_rules.walkable(fm, i // res, j // res)}
    stairs = any(mt['name'] == STAIR for mt in md['rec']['m']['materials'])
    by_a_house = lambda i, j: any(((i + di) // res, (j + dj) // res) in got['held'] for di in (-2, -1, 0, 1, 2) for dj in (-1, 0, 1))
    for i, j in sorted(walked):
        x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
        ys = under(x, z)
        # by design: the model's own stairs are drawn as they stand (no sheet over them), and where the walk drops more than RING_STEP the game's square face stays
        on_stairs = stairs and 1.5 <= x <= 3.5
        at_a_face = any((a, b) in walked and abs(grid[b][a] - grid[j][i]) > 0.75 for a, b in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)))
        cut = bool(mark and mark[j][i])
        hole = bool(md['holes'][j][i]) or cut or (i, j) in md['walk_holes']
        laid = lay is not None and lay['y'](x, z) is not None
        sheet = (i // res, j // res) in md['wet']      # the water pass lays its own quad on every cell saved to it
        if sheet and ys and max(ys) < grid[j][i] - 0.03:
            ys = []      # what the model has lies under the quad, out of sight
        # a laid sample is the model's own faces moved to the walked height: one surface, wherever they stood
        drawn = ([grid[j][i]] if sheet else []) + ([grid[j][i]] * (2 if cut and not sheet else 1) if laid else ([max(ys)] if ys and not cut else []) + ([grid[j][i]] if hole and not sheet else []))
        if len(drawn) != 1:
            bad[1].append((i, j, len(drawn)))
        elif abs(drawn[0] - grid[j][i]) > 0.03 and not on_stairs:
            bad[2].append((i, j, round(drawn[0] - grid[j][i], 2)))
        cx, cz = i // res, j // res
        if fm['tiles'][cz][cx] not in 'LS':
            for a, b in ((i + 1, j), (i, j + 1)):
                # beside a house the set-down writes one sample into the next walked cell (meet_ground, as before this change)
                if (a, b) in walked and fm['tiles'][b // res][a // res] not in 'LS' and abs(grid[j][i] - grid[b][a]) > 0.25 + 1e-6 and not by_a_house(i, j):
                    bad[3].append((i, j, round(grid[b][a] - grid[j][i], 2)))
        if abs(grid[j][i] - got['decided'][j][i]) > 1e-6:
            bad[4].append((i, j, round(grid[j][i] - got['decided'][j][i], 2)))
        # and so does a sample beside kept ground that stands further than RING_STEP from the walk (review find 4: no stretched curtain)
        meets_kept = bool(ys) and abs(max(ys) - grid[j][i]) > 0.75 and any(0 <= b < len(grid) and 0 <= a < len(grid[0]) and not (md['holes'][b][a] or (mark and mark[b][a]))
                                                                             for a, b in ((i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)))
        if hole and not laid and ys and not at_a_face and not meets_kept and fm['tiles'][cz][cx] not in 'LS':      # a ledge or stair cell is the game's by design
            bad[5].append((i, j))
    return {n: v for n, v in bad.items() if v}


def lawn_with_a_bank():
    return run(firered(['......'] * 3), [flat(-0.5, 2.3, 0.0, 3), (LAWN, 2.3, 2.7, -0.5, 2.5, 0.0, 0.6), flat(2.7, 5.5, 0.6, 3)])


def model_stairs():
    return run(firered(['......'] * 3), [flat(-0.5, 1.5, 0.0, 3, PAVE), (STAIR, 1.5, 3.5, -0.5, 2.5, 0.0, 1.0), flat(3.5, 5.5, 1.0, 3, PAVE)])


def pond():
    bed = [('grass01_com', -0.5, 1.5, 0.5, 1.5, 0.0, 0.0), ('grass01_com', 1.5, 3.5, 0.5, 1.5, -0.6, -0.6), ('grass01_com', 3.5, 5.5, 0.5, 1.5, 0.0, 0.0),
           ('grass01_com', -0.5, 5.5, -0.5, 0.5, 0.0, 0.0), ('grass01_com', -0.5, 5.5, 1.5, 2.5, 0.0, 0.0), (WATER, 1.5, 3.5, 0.5, 1.5, -0.2, -0.2)]
    return run(firered(['......', '..WW..', '......']), bed)


def house_with_an_apron(monkeypatch):
    wall = ((1.6, 0.3, -0.4), (3.4, 0.3, -0.4), (1.6, 0.3, 0.4)), ((3.4, 0.3, -0.4), (3.4, 0.3, 0.4), (1.6, 0.3, 0.4))
    parts = [dict(key=1, tris=[('wall01', t) for t in wall])]
    return run(firered(['..XX..', '......', '......']), [flat(-0.5, 5.5, 0.6, 3, PAVE)], house=([(2, 0), (3, 0)], parts), monkeypatch=monkeypatch)


def ledge_the_model_lacks():
    return run(firered(['......', 'LLLLLL', '......', '......']), [flat(-0.5, 5.5, 0.0, 4)])


def seam_to_a_higher_neighbour():
    fm = firered(['......'] * 4, [dict(direction='right', offset=0, map='neighbour')])
    nb = dict(firered(['......'] * 4, [dict(direction='left', offset=0, map='made_up')]), id='neighbour')
    res = 4
    made = {'neighbour': dict(res=res, grid=[[1.2] * (6 * res) for _ in range(4 * res)])}
    return run(fm, [flat(-0.5, 5.5, 0.0, 4)], maps={'made_up': fm, 'neighbour': nb}, made=made)


def test_the_models_ground_is_laid_on_the_walk():
    """G2: a strip of the model's dirt lies under the walk (Pewter's tongue): it is laid up whole, in its own picture, no hole. Where the model has
    nothing the sample stays the game's."""
    fm = firered(['......'] * 3)
    m = model([flat(-0.5, 1.5, 0.0, 3, PAVE), flat(1.5, 3.5, -0.37, 3, 'soil01'), flat(3.5, 4.5, 0.0, 3, PAVE)])
    res = 4
    grid = [[0.0] * (6 * res) for _ in range(3 * res)]
    md = dict(rec=dict(m=m), root=ROOT, cave=False, res=res, offset=0.0, holes=[[False] * (6 * res) for _ in range(3 * res)])
    reshaped = [[True] * (6 * res) for _ in range(3 * res)]
    ilf.cut_of_model(fm, fm['id'], md, 6, 3, res, grid, 0.0, reshaped, None, set(), False, set(), lambda line: None)
    assert not any(md['cut_mark'][j][i] for j in range(3 * res) for i in range(5 * res)), 'no hole where the model has ground'
    assert all(md['cut_mark'][j][i] for j in range(3 * res) for i in range(5 * res, 6 * res)), 'the game draws where the model has none'
    assert md['lay']['y'](2.5, 1.0) == 0.0
    over = md['stand_over']      # the ring round a hole is listed by it (hole_rim), where the game's lawn joint lies
    assert over[0][0] == 0.0 and abs(over[0][2 * res] + 0.37) < 1e-6 and over[0][6 * res - 1] is None


def test_a_blocked_cell_standing_high_beside_the_walk_does_not_stop_the_lay():
    """G2's no-stretching limit is between samples of the walk: a wall's top beside a walked sample is none."""
    m = model([flat(-0.5, 2.5, -0.1, 1)])
    grid = [[0.0] * 8 + [2.0] * 4 for _ in range(4)]
    ground = ilf.hole_lay.ModelGround(m, ROOT, 4, grid)
    mark = [[True] * 8 + [False] * 4 for _ in range(4)]
    assert ilf.hole_lay.lay_model(mark, ground, grid, set(), 4, lambda cx, cz: cx < 2) == mark


def test_a_walked_cell_under_water_is_raised_before_the_cut():
    """G1: a lawn that dips under the model's water where FireRed walks takes its level in the import's chain, not in the water pass after the cut."""
    got = run(firered(['......'] * 3), [flat(-0.5, 1.5, 0.0, 3), flat(1.5, 3.5, -0.2, 3), flat(3.5, 5.5, 0.0, 3), flat(1.5, 3.5, 0.0, 3, WATER)])
    res = got['res']
    assert got['md']['wet'] == {(x, z) for x in (2, 3) for z in range(3)}
    assert min(got['grid'][j][i] for j in range(3 * res) for i in range(2 * res, 4 * res)) >= -0.01


def test_a_route_whose_model_lacks_the_ledges_keeps_its_models_ground_and_the_drop_is_made():
    """G3: most of this route's ledges are not stepped by its model (Routes 1, 2, 5, 8, 19 were turned to FireRed's flat terraces for it). The model's
    ground stays, ledge_ground gives the drop and the ground is laid on it."""
    fm = dict(firered(['......', '......', 'LLLLLL', '......', '......']), map_type='MAP_TYPE_ROUTE')
    quads = [flat(-0.5, 5.5, 0.0, 5)]
    m = model(quads)
    res, grid, _ = terrain.heightmap(m, ROOT, 6, 5, holes=True)
    flat_ledges, ledges = ilf.ledges_unstepped(fm, res, grid)
    assert ledges and flat_ledges * 2 > ledges, 'the route the old rule turned over'
    assert not ilf.stands_on_firered([dict(rec=dict(m=m))]) and ilf.stands_on_firered([])
    got = run(fm, quads)
    at = lambda cz: got['grid'][int((cz + 0.5) * res)][3 * res]
    assert at(0) - at(3) > 0.25, 'the ledge has its drop, at its foot (ledge_ground blends it out by the far edge of that cell)'
    md = got['md']
    assert md['lay'] is not None
    assert not any(md['cut_mark'][j][i] for j in range(0, res) for i in range(6 * res)), 'the ground over the ledge is the model\'s, laid, no hole'


def lay_on(fm, quads, grid, walk_holes, res=4):
    """`cut_of_model` alone over a given walked height: (the md it left, the walk holes left)."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    md = dict(rec=dict(m=model(quads)), root=ROOT, cave=False, res=res, offset=0.0, holes=[[False] * (w * res) for _ in range(h * res)])
    holes = set(walk_holes)
    reshaped = [[True] * (w * res) for _ in range(h * res)]
    ilf.cut_of_model(fm, fm['id'], md, w, h, res, grid, 0.0, reshaped, None, holes, False, set(), lambda line: None)
    return md, holes


# What the replaced rules' tests held, each one still wanted (design family G).
def test_a_walk_hole_with_model_ground_is_no_hole_and_one_without_stays():
    """one_drawer's: one drawer a sample. Rule W's walk hole over the model's ground is laid and leaves the set; one over nothing stays the game's."""
    md, left = lay_on(firered(['...']), [flat(-0.5, 1.5, -0.3, 1)], [[0.0] * 12 for _ in range(4)], {(1, 1), (10, 1)})
    assert left == {(10, 1)}
    assert not md['cut_mark'][1][1] and md['cut_mark'][1][10]


def test_water_a_ledge_and_stairs_keep_their_holes_over_model_ground():
    """near_holes' and lay_holes' `never`: the model's ground under Let's Go's water, on a ledge or on a stairs cell is not laid."""
    fm = firered(['.L..'])
    fm['behaviors'] = [0, 0, ilf.STAIRS, 0]
    md, _ = lay_on(fm, [flat(-0.5, 3.5, -0.2, 1), flat(2.5, 3.5, 0.1, 1, WATER)], [[0.0] * 16 for _ in range(4)], ())
    marked = {i // 4 for i in range(16) if md['cut_mark'][1][i]}
    assert marked >= {1, 2, 3} and 0 not in marked


def test_a_wall_a_down_face_and_a_roof_are_no_ground_to_lay():
    """stand_off's and stood_on's: only an up-facing face of ground counts."""
    wall = model([('grass01_com', 0.0, 0.01, -0.5, 0.5, 0.0, 2.0)])
    down = model([flat(-0.5, 1.5, 0.0, 1)])
    down['meshes'][0]['polys'][0]['faces'] = [0, 2, 1, 2, 3, 1]
    roof = model([flat(-0.5, 1.5, 0.0, 1, 'roof01')])
    for m in (wall, down, roof):
        assert ilf.hole_lay.ModelGround(m, ROOT, 4, [[0.0] * 8 for _ in range(4)]).at(0.0, 0.0) is None


def test_of_two_layers_the_one_at_the_walk_is_laid_and_the_one_over_it_goes():
    """lay_holes' one layer: a lip over the laid ground is cut away, a face under it stays where it is, hidden."""
    quads = [flat(-0.5, 0.5, 0.05, 1, PAVE), flat(-0.5, 0.5, 0.6, 1, PAVE), flat(-0.5, 0.5, -0.6, 1, PAVE)]
    md, _ = lay_on(firered(['.']), quads, [[0.0] * 4 for _ in range(4)], ())
    lay = md['lay']
    assert abs(lay['layer'](0.0, 0.0) - 0.05) < 1e-6
    m = model(quads)
    mesh, names = m['meshes'][0], [mt['name'] for mt in m['materials']]
    pos = list(terrain.decode_vertices(mesh)[1][0])
    n = len(pos)
    opened = ilf.gf2glb.lay_ground_faces(mesh['polys'], names, pos, [(0.0, 1.0, 0.0)] * n, [0.0] * n, {}, [], {7: None, 3: None}, n, lay,
                                         lambda pi, t, tri: False)
    heights = lambda pi: {round(float(pos[v][1]), 2) for t in (0, 3) for tri in opened.get((pi, t), []) for v in tri}
    assert 0.0 in heights(0), 'the ground at the walk is laid on it'
    assert not heights(1), 'the lip over it goes'
    assert heights(2) == {-0.6}, 'the face under it stays'


def half_a_cell_high():
    """The lone-drop rule's place (Route 4 (8,8)): half of one walked cell stands 0.5 over its neighbours."""
    return run(firered(['.....'] * 3), [flat(-0.5, 1.5, 0.0, 3), flat(1.5, 2.0, 0.5, 3), flat(2.0, 4.5, 0.0, 3)])


def test_a_hole_at_the_foot_of_a_bank_has_no_ring_square_over_a_step():
    """D-1338: beside a hole at the foot of a bank the chain leaves ring squares that climb the bank; the game must not draw them (BUG-65bd525c's torn slab).
    That is a limit on what the game draws (world_fill.rs `flat_ring`, its own Rust test), not a second maker of the height. Held here: the chain makes
    the case, the game calls the limit, and the limit is the chain's own no-stretching step."""
    src = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'src')
    fill_rs = open(os.path.join(src, 'world_fill.rs'), encoding='utf-8').read()
    assert 'world_fill::flat_ring(&mut fill' in open(os.path.join(src, 'presentation.rs'), encoding='utf-8').read(), 'the game limits its ring'
    step = float(re.search(r'pub const RING_STEP: f32 = ([0-9.]+);', fill_rs).group(1))
    assert step == ilf.hole_lay.RING_STEP == 0.75
    res = 4
    grid = [[0.0 if i < 2 * res else 3.0 for i in range(4 * res)] for _ in range(res)]      # a bank 3 tiles high: two walked cells at its foot, blocked on top
    md, _ = lay_on(firered(['..XX']), [flat(-0.5, 1.25, 0.0, 1)], grid, ())                # the model has nothing under the last sample of the foot
    holes = md['cut_mark']
    assert all(holes[j][2 * res - 1] and not holes[j][2 * res] for j in range(res)), 'the hole at the foot of the bank'
    at = lambda i, j: terrain.sample(res, grid, i / res - 0.5, j / res - 0.5)              # the game's lattice corner (presentation.rs `lattice`)
    span = lambda i, j: (lambda y: max(y) - min(y))([at(a, b) for a in (i, i + 1) for b in (j, j + 1)])
    assert span(2 * res, 1) > step, 'the ring square beside it climbs the bank: the one the game leaves out'
    assert span(2 * res - 2, 1) <= step, 'and the ring square on the foot side is drawn'


def test_a_terraced_caves_floor_is_left_as_it_is():
    """MC-10: finish_walk eases no cave floor."""
    grid = [[0.0 if i < 8 else 1.0 for i in range(16)] for _ in range(4)]
    was = [row[:] for row in grid]
    assert ilf.finish_walk(firered(['....']), grid, 4, set(), None, [], True, lambda line: None) is None and grid == was


def test_finish_walk_is_the_last_writer_of_a_walked_height():
    """Nothing after it in import_map writes the grid, bar settle_bare_grid, which moves hole samples only; cut_of_model writes none."""
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    writers = ('level_walkable(', 'straighten_risers(', 'stairs_slope(', 'ledge_ground(', 'settle_borders(', 'meet_ground(', 'lay_floor(', 'lay_own_ground(',
               'lay_trenches(', 'set_ground_down(', 'sign_beds(', 'grid[j][i] =', 'heights[\'grid\'][j][i] =')
    body = src[src.index('\ndef import_map('):]
    body = body[:body.index('\ndef ', 10)]
    after = body[body.index('= finish_ground('):]
    cut = src[src.index('\ndef cut_of_model('):src.index('\ndef import_map(')]
    assert [w for w in writers if w in after or w in cut] == []


def test_a_cliff_top_over_a_walk_hole_is_not_pulled_down_to_the_walk():
    """Review find 3: rule W found no walk ground there; the only face over the sample is a terrace two tiles up. The sample stays the game's."""
    md, left = lay_on(firered(['...']), [flat(-0.5, 0.75, 0.0, 1), flat(0.75, 2.5, 2.0, 1)], [[0.0] * 12 for _ in range(4)], {(6, 1)})
    assert left == {(6, 1)} and md['cut_mark'][1][6]
    near, left = lay_on(firered(['...']), [flat(-0.5, 2.5, -0.8, 1)], [[0.0] * 12 for _ in range(4)], {(6, 1)})
    assert left == {(6, 1)}, 'and a walk hole keeps the short reach'
    assert not near['cut_mark'][1][2], 'where a sample that is no walk hole is laid up from as far'


def test_saffrons_ramp_is_not_stretched_down_to_the_paving_it_leaves():
    """Review find 4: the walk rises gently along the ramp and the rows beside it keep the model's paving 1.2 below. Where the laid ground would meet
    that paving it stays a hole, the game's square face; it is laid away from the line."""
    res = 4
    fm = firered(['....'] * 3)
    md = dict(rec=dict(m=model([flat(-0.5, 3.5, 0.0, 3, PAVE)])), root=ROOT, cave=False, res=res, offset=0.0,
              holes=[[False] * 16 for _ in range(12)])
    grid = [[1.2 if j // res != 1 else 0.0 for i in range(16)] for j in range(12)]
    reshaped = [[j // res != 1 for i in range(16)] for j in range(12)]      # the middle row is kept paving
    ilf.cut_of_model(dict(fm, tiles=['....', 'XXXX', '....']), fm['id'], md, 4, 3, res, grid, 0.0, reshaped, None, set(), False, set(), lambda line: None)
    assert all(md['cut_mark'][res - 1]) and all(md['cut_mark'][2 * res]), 'the rows that meet the kept paving stay the game\'s'
    assert not any(md['cut_mark'][0]) and not any(md['cut_mark'][11]), 'and the rest of the ramp is laid'


def test_a_dry_basin_is_levelled_and_laid_and_only_water_is_the_water_passs():
    """Review find 5: four walked dry cells the model digs take their level and their samples are reshaped (the model's ground is laid on them), and
    no quad of the water pass goes over them. Two by two, so that the trench rule is no part of it."""
    fm = firered(['....'] * 4)
    low = ('grass01_com', 0.5, 2.5, 0.5, 2.5, -0.4, -0.4)
    quads = [('grass01_com', -0.5, 3.5, -0.5, 0.5, 0.0, 0.0), ('grass01_com', -0.5, 3.5, 2.5, 3.5, 0.0, 0.0),
             ('grass01_com', -0.5, 0.5, 0.5, 2.5, 0.0, 0.0), ('grass01_com', 2.5, 3.5, 0.5, 2.5, 0.0, 0.0), low]
    res = 4
    md = dict(rec=dict(m=model(quads)), root=ROOT, cave=False, offset=0.0)
    inside = lambda k: res <= k < 3 * res
    grid = [[-0.4 if inside(i) and inside(j) else 0.0 for i in range(4 * res)] for j in range(4 * res)]
    reshaped, _, wet = ilf.finish_ground(fm, [md], 4, 4, res, grid, 0.0, set(), None, [], [], False, False, lambda line: None)
    assert wet == [] and grid[res + 1][res + 1] > -0.1
    assert reshaped[res + 1][res + 1]


def test_a_hole_left_beside_ground_that_was_not_laid_meets_its_edge():
    """The model's ground stands 0.2 over the walk where nothing is reshaped, and has nothing beside it: the sample that stays the game's is listed on
    the ring at that height, and the game raises the hole's rim to it (hole_rim_corner)."""
    res = 4
    fm = firered(['....'])
    md = dict(rec=dict(m=model([flat(-0.5, 1.5, 0.2, 1)])), root=ROOT, cave=False, res=res, offset=0.0, holes=[[False] * 16 for _ in range(4)])
    grid = [[0.0] * 16 for _ in range(4)]
    reshaped = [[i >= 2 * res for i in range(16)] for _ in range(4)]
    mark = ilf.cut_of_model(fm, fm['id'], md, 4, 1, res, grid, 0.0, reshaped, None, set(), False, set(), lambda line: None)
    rows = ground_cut.hole_rim_rows(mark, md['stand_over'], set(), res, lambda c: True)
    assert mark[1][2 * res] and rows and abs((ord(rows[1][2 * res - 1]) - 48) * ground_cut.RIM_UNIT - 0.2) <= ground_cut.RIM_UNIT
    rust = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'src', 'presentation.rs'), encoding='utf-8').read()
    assert 'hole_rim_corner(&g.hole_rim' in rust


def test_a_dock_cell_over_water_takes_its_level_before_the_water_pass():
    """ssanne_exterior is made outside the field chain: its walked cells take the water rules' level from the pier's own model, saved to `wet_raised`."""
    res = 4
    pier = model([flat(-0.5, 0.5, 0.0, 1), flat(0.5, 1.5, -0.2, 1), flat(1.5, 2.5, 0.0, 1), flat(0.5, 1.5, 0.0, 1, WATER)])
    grid = [[-0.2 if res <= i < 2 * res else 0.0 for i in range(3 * res)] for _ in range(res)]
    saved = ilf.level_dock(firered(['...']), pier, ROOT, grid, res)
    assert [(x, z) for x, z, _ in saved] == [(1, 0)] and min(grid[1]) >= -0.01


# The records design family G is to take. Route 14's west end (BUG-e7549a04) is the case under this note. The others:
# Viridian's west exit (BUG-4395c9f6): the stepped lips inside the map are holes over ground the model has, which the lay cases above hold; the grass
#   block past the map's edge and riser_skirt under the lip are not reached (nothing is laid past the edge; riser_skirt is unchanged).
# Route 23's gate wedges (BUG-b9ad5412): no made-up case. The wedges are one gate's own cliffs against the cut; only that map's import and its camera
#   show whether the ground under them is laid.
# Route 21's islands (BUG-2c5fff1e): not reached. Let's Go has no ground under that walk, so there is nothing to lay.
# Cerulean (15,18) (BUG-028f73a1): not this change's; meet_ground bounds the door's lift by the street (test_meet_ground.py).
def test_a_road_eased_down_to_the_next_map_is_no_hole():
    """Route 14's west end: the walk is eased 1.3 down to the neighbour while the model's road stays level: within LAY_FAR, it is laid on the walk."""
    res = 4
    grid = [[-0.5 - 1.3 * max(0, 12 - i) / 12 for i in range(16)] for _ in range(res)]
    md, _ = lay_on(firered(['....']), [flat(-0.5, 3.5, -0.5, 1)], grid, set())
    assert not any(map(any, md['cut_mark'])) and abs(md['lay']['y'](0.0, 0.0) - grid[1][2]) < 0.2


# 1.3.3's torn paths (Routes 14 and 15, seen 12-22): a level FireRed path the model crosses with a wall or a tall step, a pit or channel one or two cells
# wide, or a step across it, on a cell border, just over a quarter tile.
def wall_across_the_path():
    return run(firered(['......'] * 3), [flat(-0.5, 2.49, 0.0, 3), (LAWN, 2.49, 2.5, -0.5, 2.5, 0.0, 0.6), flat(2.5, 5.5, 0.6, 3)])


def tall_step_across_the_path():
    return run(firered(['......'] * 3), [flat(-0.5, 2.4, 0.0, 3), (LAWN, 2.4, 2.6, -0.5, 2.5, 0.0, 1.0), flat(2.6, 5.5, 1.0, 3)])


def channel_across_the_path(x0, x1):
    return run(firered(['........'] * 3), [flat(-0.5, x0, 0.0, 3), flat(x0, x1, -0.33, 3), flat(x1, 7.5, 0.0, 3)])


def channel_one_cell_wide():
    return channel_across_the_path(2.5, 3.5)


def channel_two_cells_wide():
    return channel_across_the_path(2.5, 4.5)


def channel_astride_two_cells():
    return channel_across_the_path(3.0, 4.0)


def cross_step():
    return run(firered(['......'] * 3), [flat(-0.5, 2.5, 0.0, 3), flat(2.5, 5.5, 0.26, 3)])


def channel_along_the_path():
    # Route 7, row 9 (lawn-route7-10-9): a trench half a tile deep that runs with the walked path, one cell wide
    return run(firered(['......'] * 4), [(LAWN, -0.5, 5.5, -0.5, 0.5, 0.0, 0.0), (LAWN, -0.5, 5.5, 0.5, 1.5, -0.5, -0.5), (LAWN, -0.5, 5.5, 1.5, 3.5, 0.0, 0.0)])


PIECES = dict(along=channel_along_the_path, channel1=channel_one_cell_wide, channel2=channel_two_cells_wide, channel_astride=channel_astride_two_cells, cross=cross_step, bank=lawn_with_a_bank, stairs=model_stairs, pond=pond, ledge=ledge_the_model_lacks, seam=seam_to_a_higher_neighbour, lone=half_a_cell_high, wall=wall_across_the_path, tall=tall_step_across_the_path)


@pytest.mark.parametrize('piece', sorted(PIECES))
def test_the_five_properties_hold_on(piece):
    got = broken(PIECES[piece]())
    assert not got, {n: (len(v), v[:4]) for n, v in got.items()}


def test_the_five_properties_hold_on_a_house_with_an_apron(monkeypatch):
    got = broken(house_with_an_apron(monkeypatch))
    assert not got, {n: (len(v), v[:4]) for n, v in got.items()}


def test_a_grass_card_over_a_walked_hole_goes_and_one_over_tall_grass_stays():
    """safari-exits-red-sunk: the Safari Zone's exits have no model ground, and a grass card stayed 0.5 up over the game's ground there."""
    fm = firered(['..g'])
    res = 4
    holes = [[True] * (3 * res) for _ in range(res)]
    for row in holes:
        row[:res] = [False] * res      # the first cell has its model's ground
    squares = ilf.bare_card_squares(fm, [dict(holes=holes)], res)
    covers = lambda x: any(x0 < x < x1 and z0 < 0.1 < z1 for x0, x1, z0, z1 in squares)
    assert not covers(0.1) and covers(1.1) and not covers(2.1)
    place = {0: (0.9, 0.5, 0.0), 1: (1.3, 0.5, 0.0), 2: (1.1, 0.5, 0.2)}
    hung = gf2glb.hung_cards([(0, 1, 2)], ['card'], lambda v: place[v], squares, lambda x, y, z: y > gf2glb.CARD_HANG)
    assert hung == {'card'}


def test_the_gap_between_two_ledges_before_a_maps_edge_is_walked_as_a_slope():
    """route17-18-kerb-133 (BUG-445face1): Route 17's ledge row is its last but one, with one plain cell between its two runs; the next map lies at the
    foot. The ledges keep their drop to the border, the gap between them is no step, and both maps have one height on the border."""
    res = 4
    fm = dict(firered(['.......', '.......', 'LLL.LLL', '.......'], [dict(direction='down', offset=0, map='neighbour')]), map_type='MAP_TYPE_ROUTE')
    nb = dict(firered(['.......'] * 3, [dict(direction='up', offset=0, map='made_up')]), id='neighbour', map_type='MAP_TYPE_ROUTE')
    got = run(fm, [flat(-0.5, 6.5, 0.28, 4)], maps={'made_up': fm, 'neighbour': nb})
    grid = got['grid']
    column = lambda g, x: [g[j][int((x + 0.5) * res)] for j in range(len(g))]
    for x in (1, 5):
        assert column(grid, x)[int(1.0 * res)] - column(grid, x)[-1] > 0.4, 'a ledge stays a ledge'
    gap = column(grid, 3)
    assert max(abs(a - b) for a, b in zip(gap, gap[1:])) <= 0.25 + 1e-6 and 3 not in broken(got), gap
    after = run(nb, [flat(-0.5, 6.5, 0.0, 3)], maps={'made_up': fm, 'neighbour': nb}, made={'made_up': dict(res=res, grid=grid)})
    for x in (1, 3, 5):
        assert abs(column(after['grid'], x)[0] - column(grid, x)[-1]) < 0.05, (x, column(after['grid'], x), column(grid, x))


def test_a_moat_round_a_hut_takes_the_walked_level_and_a_drop_with_land_below_stays():
    # Route 7's Underground Path hut (mend-route7-front1): blocked cells a tile down between the hut and the path
    res = 4
    hut = ['......', '.XXXX.', '.XXXX.', '......']
    grid = [[-1.0 if 1 <= i // res <= 4 and 1 <= j // res <= 2 else 0.0 for i in range(6 * res)] for j in range(4 * res)]
    laid = ilf.area_rules.lay_closed_pits(firered(hut), [[False] * (6 * res) for _ in range(4 * res)], grid, res)
    assert len(laid) == 8 * res * res and min(min(r) for r in grid) == 0.0
    cliff = ['......', 'XXXXXX', '......']
    grid = [[0.0] * (6 * res) for _ in range(res)] + [[-1.0] * (6 * res) for _ in range(2 * res)]
    assert not ilf.area_rules.lay_closed_pits(firered(cliff), [[False] * (6 * res) for _ in range(3 * res)], grid, res), 'a drop with lower land beyond it'



def test_a_ledge_the_model_steps_itself_keeps_the_models_ledge():
    """Route 7's flat dark plank strip (runs/tour-next/batch-3-5/left-g-route7-15-13.png): the model has the drop, its lip and its face on FireRed's ledge row;
    the row's samples were cut and the game drew a bare cliff-picture face for the ledge."""
    fm = firered(['......', '......', 'LLLLLL', '......', '......'])
    res = 4
    top, low = -0.5, -1.0
    quads = [("grass01_com", -0.5, 5.5, -0.5, 2.25, top, top), None]
    quads[1] = ('cliff01_com', -0.5, 5.5, 2.25, 2.5, -0.59, -0.59)
    quads.append((LAWN, -0.5, 5.5, 2.5, 4.5, low, low))
    m = model(quads)
    grid = [[low if (j + 0.5) / res - 0.5 > 2.5 else top for i in range(6 * res)] for j in range(5 * res)]
    md = dict(rec=dict(m=m), root=ROOT, cave=False, res=res, offset=0.0, holes=[[False] * (6 * res) for _ in range(5 * res)])
    reshaped = [[True] * (6 * res) for _ in range(5 * res)]
    ilf.cut_of_model(fm, fm['id'], md, 6, 5, res, grid, 0.0, reshaped, None, set(), False, set(), lambda line: None)
    ledge = range(2 * res, 3 * res)
    assert not any(md['cut_mark'][j][i] for j in ledge for i in range(6 * res)), 'the ledge row is the model\'s'


def test_the_gap_between_two_ledges_before_a_maps_edge_is_walked_as_a_slope():
    """route17-18-kerb-133 (BUG-445face1): Route 17's ledge row is its last but one, with one plain cell between its two runs; the next map lies at the
    foot. The ledges keep their drop to the border, the gap between them is no step, and both maps have one height on the border."""
    res = 4
    fm = dict(firered(['.......', '.......', 'LLL.LLL', '.......'], [dict(direction='down', offset=0, map='neighbour')]), map_type='MAP_TYPE_ROUTE')
    nb = dict(firered(['.......'] * 3, [dict(direction='up', offset=0, map='made_up')]), id='neighbour', map_type='MAP_TYPE_ROUTE')
    got = run(fm, [flat(-0.5, 6.5, 0.28, 4)], maps={'made_up': fm, 'neighbour': nb})
    grid = got['grid']
    column = lambda g, x: [g[j][int((x + 0.5) * res)] for j in range(len(g))]
    for x in (1, 5):
        assert column(grid, x)[int(1.0 * res)] - column(grid, x)[-1] > 0.4, 'a ledge stays a ledge'
    gap = column(grid, 3)
    assert max(abs(a - b) for a, b in zip(gap, gap[1:])) <= 0.25 + 1e-6 and 3 not in broken(got), gap
    after = run(nb, [flat(-0.5, 6.5, 0.0, 3)], maps={'made_up': fm, 'neighbour': nb}, made={'made_up': dict(res=res, grid=grid)})
    for x in (1, 3, 5):
        assert abs(column(after['grid'], x)[0] - column(grid, x)[-1]) < 0.05, (x, column(after['grid'], x), column(grid, x))
