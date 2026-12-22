"""ground-one-height (design reports/design-repeat-faults-1222.md, family G): made-up ground run through the whole of the ground steps
(`walk_of_map`, `set_ground_down`, `cut_of_model`), then the design's five properties on every walked sample:
  1 one surface is drawn there (the model's, laid model ground, or the game's sheet);   2 it lies within 0.03 of the walked height;
  3 two neighbouring walked samples differ by at most 0.25 (ledge and stairs cells apart);   4 nothing writes the walked height after the cut;
  5 a sample is the game's only where the model has no ground under it.
No file of a Let's Go room or map is read: every model here is made of a few flat quads."""
import os
import struct
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules          # noqa: E402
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
                map_type='MAP_TYPE_TOWN', cells=[0] * (len(rows) * len(rows[0])), tilesets=['primary/general', 'primary/general'])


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
        reshaped, own, _ = ilf.set_ground_down(fm, fm['id'], None, [job], grid, res, w, h, reshaped, lines.append)
    decided = [row[:] for row in grid]
    ilf.cut_of_model(fm, fm['id'], md, w, h, res, grid, walked['map_offset'], reshaped, walked['seam_grid'], walk_holes, False, [], set(), own, lines.append)
    md['walk_holes'] = walk_holes
    return dict(fm=fm, md=md, res=res, grid=grid, decided=decided, offset=walked['map_offset'])


def broken(got):
    """{property number: samples that break it} over the walked samples."""
    fm, md, res, grid = got['fm'], got['md'], got['res'], got['grid']
    mark, lay = md.get('cut_mark'), md.get('lay')
    tris = [t for _, t in terrain.ground_tris_of(md['rec']['m'], md['root'], False)]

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
    for i, j in sorted(walked):
        x, z = (i + 0.5) / res - 0.5, (j + 0.5) / res - 0.5
        ys = under(x, z)
        cut = bool(mark and mark[j][i])
        hole = bool(md['holes'][j][i]) or cut or (i, j) in md['walk_holes']
        laid = lay is not None and lay['y'](x, z) is not None
        drawn = ([grid[j][i]] if laid else []) + ([grid[j][i]] if hole and not laid else []) + ([max(ys)] if ys and not cut else [])
        if hole and not laid and ys and not cut:
            drawn = [max(ys), grid[j][i]]
        if len(drawn) != 1:
            bad[1].append((i, j, len(drawn)))
        elif abs(drawn[0] - grid[j][i]) > 0.03:
            bad[2].append((i, j, round(drawn[0] - grid[j][i], 2)))
        cx, cz = i // res, j // res
        if fm['tiles'][cz][cx] not in 'LS':
            for a, b in ((i + 1, j), (i, j + 1)):
                if (a, b) in walked and fm['tiles'][b // res][a // res] not in 'LS' and abs(grid[j][i] - grid[b][a]) > 0.25 + 1e-6:
                    bad[3].append((i, j, round(grid[b][a] - grid[j][i], 2)))
        if abs(grid[j][i] - got['decided'][j][i]) > 1e-6:
            bad[4].append((i, j, round(grid[j][i] - got['decided'][j][i], 2)))
        if hole and not laid and ys:
            bad[5].append((i, j))
    return {n: v for n, v in bad.items() if v}


def lawn_with_a_bank():
    return run(firered(['......'] * 3), [flat(-0.5, 2.3, 0.0, 3), (LAWN, 2.3, 2.7, -0.5, 2.5, 0.0, 0.6), flat(2.7, 5.5, 0.6, 3)])


def model_stairs():
    return run(firered(['......'] * 3), [flat(-0.5, 1.5, 0.0, 3, PAVE), (STAIR, 1.5, 3.5, -0.5, 2.5, 0.0, 1.0), flat(3.5, 5.5, 1.0, 3, PAVE)])


def pond():
    return run(firered(['......', '..WW..', '......']), [flat(-0.5, 5.5, 0.0, 3), flat(1.5, 3.5, -0.2, 3, WATER)])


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


PIECES = dict(bank=lawn_with_a_bank, stairs=model_stairs, pond=pond, ledge=ledge_the_model_lacks, seam=seam_to_a_higher_neighbour)


@pytest.mark.parametrize('piece', sorted(PIECES))
def test_the_five_properties_hold_on(piece):
    got = broken(PIECES[piece]())
    assert not got, {n: (len(v), v[:4]) for n, v in got.items()}


def test_the_five_properties_hold_on_a_house_with_an_apron(monkeypatch):
    got = broken(house_with_an_apron(monkeypatch))
    assert not got, {n: (len(v), v[:4]) for n, v in got.items()}
