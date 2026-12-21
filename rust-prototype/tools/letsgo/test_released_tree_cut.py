"""relfit (BUG-c7f94c15): see released_trees.py. Made-up glb, no game files."""
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as ilf  # noqa: E402
import released_trees  # noqa: E402

TREE = {'extras': {'lg': {'shader': 'FieldTreeShader05'}}, 'name': 'tree001'}
OTHER = {'extras': {'lg': {'shader': 'FieldObjectShader'}}, 'name': 'house'}


def make_glb():
    """Two primitives of two triangles each (positions then indices): a tree's and a house's."""
    tri_a = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (5, 0, 5), (6, 0, 5), (5, 1, 5)]
    tri_b = [(10, 0, 0), (11, 0, 0), (10, 1, 0), (15, 0, 5), (16, 0, 5), (15, 1, 5)]
    binary = bytearray()
    views, accessors, prims = [], [], []
    for mat, pts in ((0, tri_a), (1, tri_b)):
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=72))
        for p in pts:
            binary += struct.pack('<3f', *p)
        accessors.append(dict(bufferView=len(views) - 1, componentType=5126, count=6, type='VEC3'))
        pos = len(accessors) - 1
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=12))
        binary += struct.pack('<6H', 0, 1, 2, 3, 4, 5)
        accessors.append(dict(bufferView=len(views) - 1, componentType=5123, count=6, type='SCALAR'))
        prims.append(dict(attributes={'POSITION': pos}, indices=len(accessors) - 1, material=mat))
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=views, accessors=accessors, materials=[TREE, OTHER], meshes=[dict(primitives=prims)])
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    body = struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(binary), b'BIN\0') + bytes(binary)
    return b'glTF' + struct.pack('<II', 2, 12 + len(body)) + body


def parse(glb):
    n = struct.unpack_from('<I', glb, 12)[0]
    j = json.loads(glb[20:20 + n])
    size = struct.unpack_from('<I', glb, 20 + n)[0]
    return j, glb[28 + n:28 + n + size]


def indices(j, binary, prim):
    a = j['accessors'][prim['indices']]
    v = j['bufferViews'][a['bufferView']]
    return list(struct.unpack_from('<%dH' % a['count'], binary, v['byteOffset']))


def test_a_doomed_tree_triangle_is_taken_out_and_nothing_else_of_the_file_changes():
    glb = make_glb()
    out = released_trees.cut_triangles(glb, lambda t: t[0][0] == 5)         # the tree's second triangle
    assert out != glb, 'a triangle was cut'
    j0, b0 = parse(glb)
    j1, b1 = parse(out)
    tree, house = j1['meshes'][0]['primitives']
    assert indices(j1, b1, tree) == [0, 1, 2], 'the tree lost its doomed triangle'
    assert indices(j1, b1, house) == [0, 1, 2, 3, 4, 5], 'the house is untouched'
    j0['accessors'][j0['meshes'][0]['primitives'][0]['indices']]['count'] = 3
    assert j0 == j1, 'only the tree index count changed in the JSON'
    v = j0['bufferViews']
    for k in range(len(v)):
        lo, hi = v[k]['byteOffset'], v[k]['byteOffset'] + v[k]['byteLength']
        if k != 1:
            assert b0[lo:hi] == b1[lo:hi], f'bufferView {k} is byte for byte as it was'


def test_a_house_triangle_is_never_cut_and_cutting_again_changes_nothing():
    glb = make_glb()
    assert released_trees.cut_triangles(glb, lambda t: t[0][0] == 15) == glb, 'a triangle of a house is no tree triangle'
    once = released_trees.cut_triangles(glb, lambda t: t[0][0] == 5)
    assert once != glb
    assert released_trees.cut_triangles(once, lambda t: t[0][0] == 5) == once, 'a file already cut is not written again'


def test_the_setup_row_names_the_released_maps_from_the_rule():
    ids = released_trees.released_ids(ilf.MAPS)
    assert ids == ['pallet', 'route1'], ids
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'released-maps-trees-low-crown-cut.json')
    assert os.path.exists(row), 'the row of 1.2.0 is missing'
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.2.0' and j['areas'] == ids


# ---- which triangles are cut (released_tree_doomed), on a small made-up model: no Let's Go files ----

def _tree(cx, cz, crown_y):
    """A made-up tree part: a trunk triangle ('miki') and a crown fan of 'happa' triangles at height crown_y, radius 1.6 round (cx, cz)."""
    import math
    tris = [('miki', ((cx - 0.1, 0.0, cz - 0.1), (cx + 0.1, 0.0, cz - 0.1), (cx + 0.1, 1.0, cz + 0.1)))]
    for i in range(8):
        a, b = 2 * math.pi * i / 8, 2 * math.pi * (i + 1) / 8
        tris.append(('happa', ((cx, crown_y, cz), (cx + 1.6 * math.cos(a), crown_y, cz + 1.6 * math.sin(a)), (cx + 1.6 * math.cos(b), crown_y, cz + 1.6 * math.sin(b)))))
    return dict(key=(cx, cz), kind='tree', tris=tris, bbox=(cx - 1.6, cx + 1.6, cz - 1.6, cz + 1.6), centre=(cx, cz))


def _glb_of(tris, trunk=()):
    """A binary glTF with one tree primitive holding `tris` (positions, then indices); with `trunk` a second primitive of the house's shader (FieldObjectShader)
    holds those, as in Let's Go's files: a tree's trunk (a `miki` material) is not in the tree shader's primitive."""
    binary = bytearray()
    views, accessors, prims = [], [], []
    for mat, group in ((0, tris), (1, trunk)):
        if not group:
            continue
        pos = [v for t in group for v in t]
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=12 * len(pos)))
        for p in pos:
            binary += struct.pack('<3f', *p)
        accessors.append(dict(bufferView=len(views) - 1, componentType=5126, count=len(pos), type='VEC3'))
        a = len(accessors) - 1
        views.append(dict(buffer=0, byteOffset=len(binary), byteLength=2 * len(pos)))
        binary += struct.pack('<%dH' % len(pos), *range(len(pos)))
        accessors.append(dict(bufferView=len(views) - 1, componentType=5123, count=len(pos), type='SCALAR'))
        prims.append(dict(attributes={'POSITION': a}, indices=len(accessors) - 1, material=mat))
    binary += b'\0' * (-len(binary) % 4)
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=len(binary))], bufferViews=views, accessors=accessors, materials=[TREE, OTHER], meshes=[dict(primitives=prims)])
    js = json.dumps(j, separators=(',', ':')).encode()
    js += b' ' * (-len(js) % 4)
    body = struct.pack('<I4s', len(js), b'JSON') + js + struct.pack('<I4s', len(binary), b'BIN\0') + bytes(binary)
    return b'glTF' + struct.pack('<II', 2, 12 + len(body)) + body


def _r(tri):
    """A triangle to a thousandth: the file holds float32."""
    return tuple(tuple(round(c, 3) for c in v) for v in tri)


def _kept_triangles(glb):
    j, b = parse(glb)
    out = []
    for prim in j['meshes'][0]['primitives']:
        idx = indices(j, b, prim)
        pa = j['accessors'][prim['attributes']['POSITION']]
        at = j['bufferViews'][pa['bufferView']]['byteOffset']
        pos = struct.unpack_from('<%df' % (3 * pa['count']), b, at)
        out += [_r(tuple(tuple(pos[3 * i:3 * i + 3]) for i in idx[t:t + 3])) for t in range(0, len(idx), 3)]
    return out


def test_the_step_cuts_only_the_low_crown_of_a_tree_and_not_its_trunk():
    fm = dict(tiles=['.' * 12 for _ in range(12)])
    fm['tiles'][2] = '..X.........'                                       # the one cell FireRed blocks: (2, 2)
    blocked_low = _tree(2.0, 2.0, 1.0)                                     # crown at 1.0 over the cells round the blocked one: below head height
    blocked_high = _tree(2.0, 2.0, 2.4)
    open_low = _tree(8.0, 8.0, 1.0)                                        # a tree on a cell one walks on: cut too (trees cause D; own test below)
    ground = lambda x, z: 0.0

    def run(*trees):
        raw = [t for p in trees for _, t in p['tris']]
        glb = _glb_of(raw)
        out = released_trees.cut_triangles(glb, ilf.released_tree_doomed(list(trees), fm, ground))
        return [_r(t) for t in raw], _kept_triangles(out)

    tris, kept = run(blocked_low, open_low)
    gone = [t for t in tris if t not in kept]
    # Old design: only the tree on the blocked cell lost its crown. New decision (trees cause D): every tree does, so both trees' crowns may go.
    crown_low = [_r(t) for p in (blocked_low, open_low) for n, t in p['tris'] if n == 'happa']
    assert gone and all(t in crown_low for t in gone), 'only crown triangles are cut'
    assert any(t in gone for t in [_r(t) for n, t in blocked_low['tris'] if n == 'happa']), 'the tree on the blocked cell is cut'
    assert all(_r(t) in kept for n, t in blocked_low['tris'] if n == 'miki'), 'the trunk stays'
    assert all(_r(t) in kept for n, t in open_low['tris'] if n == 'miki'), 'the trunk of a tree on a walkable cell stays'
    tris, kept = run(blocked_high)
    assert kept == tris, 'a crown above head height is not cut'


def test_a_tree_standing_on_a_walkable_cell_of_a_released_map_loses_its_low_crown_too():
    # trees cause D (BUG-f7011e49): the crown cut runs on every tree wherever its middle stands, released maps (Pallet Town, Route 1) included.
    fm = dict(tiles=['.' * 12 for _ in range(12)])
    open_low, open_high = _tree(8.0, 8.0, 1.0), _tree(8.0, 8.0, 2.4)
    ground = lambda x, z: 0.0
    raw = [t for _, t in open_low['tris']]
    out = released_trees.cut_triangles(_glb_of(raw), ilf.released_tree_doomed([open_low], fm, ground))
    kept = _kept_triangles(out)
    crown = [_r(t) for n, t in open_low['tris'] if n == 'happa']
    gone = [_r(t) for t in raw if _r(t) not in kept]
    assert gone and all(t in crown for t in gone), 'the low crown triangles go, and only those'
    assert all(_r(t) in kept for n, t in open_low['tris'] if n == 'miki'), 'the trunk stays'
    raw = [t for _, t in open_high['tris']]
    out = released_trees.cut_triangles(_glb_of(raw), ilf.released_tree_doomed([open_high], fm, ground))
    assert _kept_triangles(out) == [_r(t) for t in raw], 'a crown above head height is not cut'


# ---- c7f94c15: the frame. The released files hold Let's Go units (100 a tile); a map's model is placed at its own root (Route 1's is not Pallet Town's) ----

ROUTE1_ROOT = (-8.86, 40.09, 0.01)       # Pallet Town's (-8.86, 0.09) moved 40 tiles north: letsgo_released.same_frame over Pallet's 'up' connection to Route 1 (40 rows)


def test_a_released_maps_root_is_the_one_the_released_importer_places_it_at():
    import importlib.util
    fms = ilf.world()
    assert ilf.released_root('pallet', fms) == (-8.86, 0.09, 0.01)
    got = ilf.released_root('route1', fms)
    assert [round(c, 4) for c in got] == [round(c, 4) for c in ROUTE1_ROOT], got
    # and it is what the released importer itself computes (its same_frame over the same world table)
    spec = importlib.util.spec_from_file_location('released_importer_for_root', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'letsgo_released', 'import_letsgo_field.py'))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    want = mod.same_frame(fms, mod.PALLET, 'pallet', 'route1')
    assert [round(c, 4) for c in got] == [round(c, 4) for c in want], (got, want)


def _raw_of(tile_tris, root):
    tx, tz, s = root
    return [tuple(((v[0] - tx) / s, v[1] / s, (v[2] - tz) / s) for v in t) for t in tile_tris]


def _placed(raw_tris_by_name, root):
    """The parts the importer reads a model as at `root`: each raw vertex x s + root (world_fit.Placed)."""
    tx, tz, s = root
    tris = [(n, tuple((v[0] * s + tx, v[1] * s, v[2] * s + tz) for v in t)) for n, t in raw_tris_by_name]
    xs = [v[0] for _, t in tris for v in t]
    zs = [v[2] for _, t in tris for v in t]
    return dict(key=(0, 0), kind='tree', tris=tris, bbox=(min(xs), max(xs), min(zs), max(zs)), centre=((min(xs) + max(xs)) / 2, (min(zs) + max(zs)) / 2))


def test_the_step_cuts_route_1s_low_crown_in_the_files_own_units(tmp_path):
    """The step on a made-up Route 1 tree: a walkable cell of the real Route 1 walk file, a crown at head height over it, the file holding raw units
    placed at Route 1's own root. The old step placed the model at Pallet Town's root and compared tiles with raw units: it cut nothing."""
    import area_rules
    fms = ilf.world()
    fm = fms['route1']
    cell = next((x, z) for z in range(10, 30) for x in range(6, 14) if area_rules.walkable(fm, x, z) and all(area_rules.walkable(fm, x + dx, z + dz) for dx in (-1, 0, 1) for dz in (-1, 0, 1)))
    tree = _tree(cell[0] + 0.5, cell[1] + 0.5, 1.0)                     # tile frame: a crown at 1.0 over open ground
    raw_named = [(n, _raw_of([t], ROUTE1_ROOT)[0]) for n, t in tree['tris']]
    # 1.3.1: as in Let's Go's files the trunk (`miki`) is its own primitive, of the object shader: the tree shader's primitive holds the crown (the cut decides on the file's own triangles)
    (tmp_path / 'route1_0.glb').write_bytes(_glb_of([t for n, t in raw_named if n == 'happa'], [t for n, t in raw_named if n == 'miki']))
    for mid in ('pallet', 'route1'):
        h, w = len(fms[mid]['tiles']), len(fms[mid]['tiles'][0])
        json.dump(dict(res=1, grid=[[0.0] * w for _ in range(h)]), open(tmp_path / (mid + '_height.json'), 'w'))

    class Models:
        def get(self, area, name, root):
            return dict(name=name, root=root)

        def aparts(self, rec):
            return [_placed(raw_named, rec['root'])] if rec['name'] == ilf.RELEASED_MODEL['route1'] else []

    before = (tmp_path / 'route1_0.glb').read_bytes()
    ilf.released_tree_cut(str(tmp_path), Models(), fms, log=lambda *a: None)
    after = (tmp_path / 'route1_0.glb').read_bytes()
    assert after != before, 'Route 1 trees lost nothing: the cut missed every triangle'
    kept = _kept_triangles(after)
    raw = [_r(t) for _, t in raw_named]
    crown = [_r(t) for n, t in raw_named if n == 'happa']
    gone = [t for t in raw if t not in kept]
    assert gone and all(t in crown for t in gone), 'only crown triangles go'
    assert len(gone) == len(crown), 'every low crown triangle over the open ground goes'
    assert all(_r(t) in kept for n, t in raw_named if n == 'miki'), 'the trunk stays'


def test_the_workers_cut_the_same_files_and_say_the_same_lines_in_the_same_order(tmp_path, monkeypatch):
    """released_tree_cut_in_workers: each map cut by a worker over a work folder of its own; the files and the lines are the serial step's."""
    import area_rules
    import shutil
    fms = ilf.world()
    fm = fms['route1']
    cell = next((x, z) for z in range(10, 30) for x in range(6, 14) if area_rules.walkable(fm, x, z) and all(area_rules.walkable(fm, x + dx, z + dz) for dx in (-1, 0, 1) for dz in (-1, 0, 1)))
    tree = _tree(cell[0] + 0.5, cell[1] + 0.5, 1.0)
    raw_named = [(n, _raw_of([t], ROUTE1_ROOT)[0]) for n, t in tree['tris']]

    def folder(name):
        d = tmp_path / name
        d.mkdir()
        (d / 'route1_0.glb').write_bytes(_glb_of([t for _, t in raw_named]))
        for mid in ('pallet', 'route1'):
            h, w = len(fms[mid]['tiles']), len(fms[mid]['tiles'][0])
            json.dump(dict(res=1, grid=[[0.0] * w for _ in range(h)]), open(d / (mid + '_height.json'), 'w'))
        return d

    class Models:
        def __init__(self, romfs=None, work=None):
            self.work = work

        def get(self, area, name, root):
            if self.work:
                open(os.path.join(self.work, name + '.gfbmdl'), 'wb').close()      # the real Models.get writes the model there and does not make the folder: the worker's start does
            return dict(name=name, root=root)

        def aparts(self, rec):
            return [_placed(raw_named, rec['root'])] if rec['name'] == ilf.RELEASED_MODEL['route1'] else []

    serial, parallel, work = folder('serial'), folder('parallel'), tmp_path / 'work'
    said_a, said_b = [], []
    ilf.released_tree_cut(str(serial), Models(), fms, log=said_a.append)
    monkeypatch.setattr(ilf, 'Models', Models)
    monkeypatch.setattr(ilf.par, 'workers', lambda n: 1)
    ilf.released_tree_cut_in_workers(str(parallel), 'romfs', str(work), fms, log=said_b.append)
    assert said_a and said_a == said_b
    assert (serial / 'route1_0.glb').read_bytes() == (parallel / 'route1_0.glb').read_bytes()
    assert [f for f in os.listdir(work) if f.startswith('treecut-')] == [] if work.exists() else True


def test_the_row_of_1_2_2_makes_the_cut_again_on_the_released_maps_from_the_rule():
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'released-maps-tree-cut-lands-on-the-trees.json')
    j = json.load(open(row, encoding='utf-8'))
    assert j['at'] == '1.2.2' and j['areas'] == released_trees.released_ids(ilf.MAPS)


def test_a_lifted_tree_in_the_file_is_cut_by_the_rule_on_the_files_own_triangles():
    """1.3.1, Route 1: the released importer lifts and fits each tree on its own, so a tree's triangle in the file is not at the place the model has it, and the
    cut that looked the model's triangles up in the file by their place found none (Route 1: 0 of 1,630 matched; 20 cells kept their low leaves). The cut now
    decides on the file's triangles: here the model's crown is over head height (2.4) and the file's copy was lowered to 1.0 over the ground."""
    fm = dict(tiles=['.' * 12 for _ in range(12)])
    fm['tiles'][2] = '..X.........'
    ground = lambda x, z: 0.0
    model = _tree(2.0, 2.0, 2.4)
    drawn = _tree(2.0, 2.0, 1.0)                                          # what the file holds: the same tree lowered by 1.4
    raw = [t for _, t in drawn['tris'] if t[0][1] > 0.5]                  # the crown fan only (the trunk is another material in the file)
    glb = _glb_of(raw)
    old = released_trees.cut_triangles(glb, ilf.released_tree_doomed([model], fm, ground))
    assert old == glb, 'the lookup by the model\'s place finds nothing: the file keeps its low crown (the cause)'
    out = released_trees.cut_by_primitive(glb, ilf.released_tree_decide(fm, ground, (0.0, 0.0, 1.0)))
    kept = _kept_triangles(out)
    assert len(kept) < len(raw), 'the low crown over the cells one walks on is cut'
    again = released_trees.cut_by_primitive(out, ilf.released_tree_decide(fm, ground, (0.0, 0.0, 1.0)))
    assert again == out, 'cutting again changes nothing'
    high = _glb_of([t for _, t in _tree(8.0, 8.0, 2.4)['tris'] if t[0][1] > 0.5])
    assert released_trees.cut_by_primitive(high, ilf.released_tree_decide(fm, ground, (0.0, 0.0, 1.0))) == high, 'a crown over head height is left'
