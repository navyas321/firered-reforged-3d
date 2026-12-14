"""SF-5b: a thing SF-5 takes away that lay over the ground (a flower bed: a ring of logs round a sheet of soil) leaves the ground Let's Go
painted under it for it; where that ground is of a kind no ground round it is, it takes the paint of the ground round it, so the ground reads
as one kind. Viridian City's bed in front of the Mart (town002_00 kadan02_002_00) left a flat green square (the lawn under the bed) on the
plaza's soil. The last test needs your own Let's Go files (FIRERED_LETSGO_ROMFS, or skipped)."""
import json
import os
import struct
import sys
import tempfile

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules as a  # noqa: E402
import gf2glb  # noqa: E402

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
GROUND = 3.5
SOIL, LAWN = (255, 255, 255, 255), (46, 122, 110, 255)      # Let's Go's own paint: soil weight 1.0 round the bed, 0.18 (lawn) under it


def part(key, name, tris, kind='prop'):
    vs = [v for t in tris for v in t]
    xs, zs = [v[0] for v in vs], [v[2] for v in vs]
    bbox = (min(xs), max(xs), min(zs), max(zs))
    return dict(group=key[0], first=key[1], key=key, path='obj/' + name, kind=kind, tris=[(name, t) for t in tris], bbox=bbox,
                centre=((bbox[0] + bbox[1]) / 2, (bbox[2] + bbox[3]) / 2), low=min(v[1] for v in vs))


def sheet(key, x0, x1, z0, z1, y, name='plant03_area02'):
    return part(key, name, [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))])


def log(key, x0, x1, z0, z1):
    """A log of the bed's ring: low at the ground, up to 0.36 over it."""
    return part(key, 'plant02_area02', [((x0, GROUND - 0.02, z0), (x1, GROUND + 0.34, z0), (x1, GROUND - 0.02, z1)),
                                        ((x0, GROUND - 0.02, z0), (x0, GROUND + 0.34, z1), (x1, GROUND - 0.02, z1))])


def bed(first=0):
    """Viridian's bed in small: four logs round a sheet of soil 0.09 over the ground, x 32.6..37.2, z 22.3..25.5."""
    return [log((64, first), 32.56, 37.17, 22.28, 22.5), log((64, first + 1), 32.56, 37.17, 25.26, 25.48),
            log((64, first + 2), 32.56, 32.78, 22.28, 25.48), log((64, first + 3), 36.95, 37.17, 22.28, 25.48),
            sheet((65, first), 32.71, 37.01, 22.40, 25.27, GROUND + 0.09)]


ground = lambda x, z: GROUND


def test_a_bed_taken_away_gives_its_whole_box_logs_and_all():
    parts = bed()
    got = a.covered_ground(parts, {p['key'] for p in parts}, ground)
    assert got == [(32.56, 37.17, 22.28, 25.48)]


def test_a_bed_that_stays_or_stays_in_part_gives_nothing():
    parts = bed()
    assert a.covered_ground(parts, set(), ground) == []
    assert a.covered_ground(parts, {p['key'] for p in parts[:4]}, ground) == [], 'the sheet itself was not taken'


def test_only_a_sheet_lying_on_the_ground_over_a_cell_covers_it():
    slat = sheet((70, 0), 14.61, 16.21, 23.57, 23.65, GROUND + 0.15, 'roadbench02_area07')      # a bench's slat: flat, a tenth of a cell
    high = sheet((71, 0), 10.0, 12.0, 10.0, 12.0, GROUND + 0.5, 'roof01')                       # flat and wide, half a cell over the ground
    sunk = sheet((72, 0), 20.0, 22.0, 10.0, 12.0, GROUND - 0.5, 'plant03_area02')
    tilted = part((73, 0), 'plant03_area02', [((0.0, GROUND, 0.0), (2.0, GROUND + 0.2, 0.0), (2.0, GROUND, 2.0))])
    tree = sheet((74, 0), 40.0, 44.0, 10.0, 14.0, GROUND + 0.01, 'area02_tree2_shadow1')
    tree['kind'] = 'tree'                                                                       # a tree's shadow goes with its tree (SF-7)
    parts = [slat, high, sunk, tilted, tree]
    assert not any(a.is_sheet(p, ground) for p in (slat, high, sunk, tilted))
    assert a.covered_ground(parts, {p['key'] for p in parts}, ground) == []


def grid(paint, xs=range(0, 601, 50), zs=range(0, 501, 50)):
    """Ground vertices on a 50-unit grid (half a cell), each painted by paint(x, z)."""
    xz = [(float(x), float(z)) for z in zs for x in xs]
    return xz, [paint(x, z) for x, z in xz]


BOX = (140.0, 460.0, 140.0, 360.0)
inside = lambda x, z: BOX[0] <= x <= BOX[1] and BOX[2] <= z <= BOX[3]


def test_a_lawn_under_the_bed_on_a_soil_plaza_takes_the_soil_round_it():
    xz, cols = grid(lambda x, z: LAWN if inside(x, z) else SOIL)
    out, done = gf2glb.repaint_under(xz, cols, list(range(len(xz))), [BOX])
    assert done == {v for v, (x, z) in enumerate(xz) if inside(x, z)} and done
    assert all(c == SOIL for c in out), 'the ground reads as one kind: the soil round the bed'
    assert cols[next(iter(done))] == LAWN, 'the colours handed in are not changed'


def test_the_ground_round_the_box_of_both_kinds_or_of_the_kind_under_it_is_left_as_let_s_go_paints_it():
    # Pewter's beds: lawn under them and lawn beside them too; Cerulean's fountain: soil under it and soil round it
    edge = lambda x, z: x == 100.0 and z == 200.0
    xz, cols = grid(lambda x, z: LAWN if inside(x, z) or edge(x, z) else SOIL)
    assert gf2glb.repaint_under(xz, cols, list(range(len(xz))), [BOX]) == (cols, set())
    xz, cols = grid(lambda x, z: SOIL)
    assert gf2glb.repaint_under(xz, cols, list(range(len(xz))), [BOX]) == (cols, set())


def test_only_ground_vertices_are_read_and_repainted():
    xz, cols = grid(lambda x, z: LAWN if inside(x, z) else SOIL)
    tree_v = {v for v, (x, z) in enumerate(xz) if x == 300.0 and z == 250.0}      # a vertex of another thing's face under the box
    out, done = gf2glb.repaint_under(xz, cols, [v for v in range(len(xz)) if v not in tree_v], [BOX])
    assert not done & tree_v and all(out[v] == LAWN for v in tree_v)
    assert all(out[v] == SOIL for v in done)


def test_each_vertex_takes_the_nearest_paint_round_the_box():
    tint = (230, 200, 160, 255)                                                  # soil with its own tint east of the box
    xz, cols = grid(lambda x, z: LAWN if inside(x, z) else (tint if x > BOX[1] else SOIL))
    out, done = gf2glb.repaint_under(xz, cols, list(range(len(xz))), [BOX])
    east = {v for v in done if xz[v][0] == 450.0 and 200.0 <= xz[v][1] <= 300.0}
    west = {v for v in done if xz[v][0] == 150.0}
    assert east and west and all(out[v] == tint for v in east) and all(out[v] == SOIL for v in west)


def _soil_weights(path, x0, x1, z0, z1):
    """{(x, z) tiles: soil weight} of the vertices of the soil layers (`*_soil` materials, alpha = the soil weight) inside the box."""
    b = open(path, 'rb').read()
    n = struct.unpack_from('<I', b, 12)[0]
    j = json.loads(b[20:20 + n])
    bs = 20 + n + 8

    def acc(i):
        ac = j['accessors'][i]
        bv = j['bufferViews'][ac['bufferView']]
        comp = {'SCALAR': 1, 'VEC3': 3, 'VEC4': 4}[ac['type']]
        fmt = {5126: 'f', 5125: 'I'}[ac['componentType']]
        off = bs + bv.get('byteOffset', 0) + ac.get('byteOffset', 0)
        stride = bv.get('byteStride', struct.calcsize(fmt) * comp)
        return [struct.unpack_from('<%d%s' % (comp, fmt), b, off + k * stride) for k in range(ac['count'])]
    root = next(nd for nd in j['nodes'] if nd.get('name') == 'letsgo_root')
    (tx, _, tz), s = root['translation'], root['scale'][0]
    out = {}
    for nd in j['nodes']:
        for p in j['meshes'][nd['mesh']]['primitives'] if 'mesh' in nd else []:
            if not j['materials'][p['material']]['name'].endswith('_soil'):
                continue
            pos, col = acc(p['attributes']['POSITION']), acc(p['attributes']['COLOR_0'])
            for v in {k[0] for k in acc(p['indices'])}:
                x, z = pos[v][0] * s + tx, pos[v][2] * s + tz
                if x0 <= x <= x1 and z0 <= z <= z1:
                    out[(round(x, 2), round(z, 2))] = col[v][3]
    return out


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_viridians_flower_bed_in_front_of_the_mart_leaves_the_plazas_soil_not_a_lawn():
    import import_letsgo_field as imp
    import terrain
    work = tempfile.mkdtemp()
    models = imp.Models(ROMFS, work)
    row = imp.plan()['viridian'][0]
    root = (row['root'][0], row['root'][1], imp.SCALE)
    rec = models.get(row['area'], row['model'], root)
    fm = imp.world()['viridian']
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    res, hgrid, _ = terrain.heightmap(rec['m'], root, w, h, holes=True)
    own = lambda x, z: terrain.sample(res, hgrid, x, z)
    parts = models.aparts(rec)
    taken, _, _ = a.cull(parts, fm, own, log=lambda *_: None)
    covers = a.covered_ground(parts, taken, own)
    beds = [c for c in covers if c[0] < 35.0 < c[1] and c[2] < 24.0 < c[3]]
    assert len(beds) == 1, covers                                   # the bed, logs and soil, on FireRed's flowers (cell 34, 25)
    x0, x1, z0, z1 = beds[0]
    assert abs(x0 - 32.56) < 0.02 and abs(x1 - 37.17) < 0.02 and abs(z0 - 22.28) < 0.02 and abs(z1 - 25.48) < 0.02
    tx, tz, s = root
    ground_groups = {gi for gi, g_ in enumerate(rec['m']['groups'])
                     if any((rec['m']['materials'][p['material']]['shader'] or '').startswith('FieldGroundShader') for p in rec['m']['meshes'][g_['mesh']]['polys'])}
    skip = {(p['group'], p['first']) for p in rec['wparts'] if p['group'] not in ground_groups}    # the ground alone: the rule is the ground's
    under = [((x0 - tx) / s, (x1 - tx) / s, (z0 - tz) / s, (z1 - tz) / s)]
    before, after = os.path.join(work, 'before.glb'), os.path.join(work, 'after.glb')
    gf2glb.convert(rec['tmp'], rec['texdir'], before, root=root, skip_parts=skip)
    gf2glb.convert(rec['tmp'], rec['texdir'], after, root=root, skip_parts=skip, under=under)
    was, now = _soil_weights(before, x0, x1, z0, z1), _soil_weights(after, x0, x1, z0, z1)
    assert was and min(was.values()) < 0.5, "the lawn Let's Go paints under its bed"
    assert now.keys() == was.keys() and min(now.values()) > 0.99, 'the plaza soil under where the bed stood'
    ring = lambda path: _soil_weights(path, x0 - 0.5, x1 + 0.5, z0 - 0.5, z1 + 0.5)
    assert {k: v for k, v in ring(after).items() if k not in now} == {k: v for k, v in ring(before).items() if k not in was}, 'nothing round it changes'
