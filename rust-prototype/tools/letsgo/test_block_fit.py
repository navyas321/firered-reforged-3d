"""buildings-fit-block (BUG-23a37e5d, BUG-437c91de, BUG-dbd6831c): a building fits FireRed's block and its doorway is cut at the entry. Made-up maps and houses,
written as the importer writes a placed building (a root scaled 0.01), run through the step to its end and read back through the root."""
import struct

import block_fit
import scene_ground


def _glb(path, quads):
    """One primitive of the quads (each four (x, y, z) in tiles), under a `letsgo_root` node of scale 0.01."""
    pos, idx = [], []
    for q in quads:
        base = len(pos)
        pos += [(x * 100, y * 100, z * 100) for x, y, z in q]
        idx += [base, base + 1, base + 2, base, base + 2, base + 3]
    j = dict(asset=dict(version='2.0'), buffers=[dict(byteLength=0)], bufferViews=[], accessors=[], materials=[dict(name='house')],
             meshes=[], nodes=[dict(name='letsgo_root', scale=[0.01] * 3, translation=[0.0, 0.0, 0.0], children=[1]), dict(name='house', mesh=0)],
             scenes=[dict(nodes=[0])], scene=0)
    blob = bytearray()
    flat = lambda vs: b''.join(struct.pack('<%df' % len(v), *v) for v in vs)
    mm = ([min(p[k] for p in pos) for k in range(3)], [max(p[k] for p in pos) for k in range(3)])
    attrs = dict(POSITION=scene_ground._add(j, blob, flat(pos), 'VEC3', 5126, 34962, len(pos), mm),
                 TEXCOORD_0=scene_ground._add(j, blob, flat([(0.0, 0.0)] * len(pos)), 'VEC2', 5126, 34962, len(pos)))
    ind = scene_ground._add(j, blob, struct.pack('<%dI' % len(idx), *idx), 'SCALAR', 5125, 34963, len(idx))
    j['meshes'].append(dict(primitives=[dict(attributes=attrs, indices=ind, material=0)]))
    scene_ground._write(str(path), j, blob)
    return str(path)


def _front(x0, x1, z, y1=2.0):
    return [(x0, 0, z), (x1, 0, z), (x1, y1, z), (x0, y1, z)]


def _end(x, z0, z1, y1=2.0, east=True):
    q = [(x, 0, z1), (x, 0, z0), (x, y1, z0), (x, y1, z1)]
    return q if east else q[::-1]


def _house(x0, x1, z0, z1, west=True, east=True):
    """Front and back walls, the two ends where asked, and a roof."""
    quads = [_front(x0, x1, z1), _front(x0, x1, z0)[::-1], [(x0, 2, z1), (x1, 2, z1), (x1, 2, z0), (x0, 2, z0)]]
    if east:
        quads.append(_end(x1, z0, z1))
    if west:
        quads.append(_end(x0, z0, z1, east=False))
    return quads


def _map(rows, warps=()):
    """rows: 'X' a building cell, '.' walked. `warps`: {(x, z): behaviour}."""
    w, h = len(rows[0]), len(rows)
    behaviours = [0] * (w * h)
    for (x, z), b in dict(warps).items():
        behaviours[z * w + x] = b
    return dict(tiles=list(rows), behaviors=behaviours, cells=[1] * (w * h), map_type=None)


def _entry(cells):
    return dict(cells=cells, at=(cells[0][0], cells[0][1]), kind='gate', map='inside')


def _walls(path):
    return block_fit.walls_box(block_fit.read_tris(path))


def _in_box(tris, box):
    """Is any point sampled on a triangle strictly inside the box?"""
    for t in tris:
        for a, b in ((0.34, 0.33), (0.1, 0.1), (0.8, 0.1), (0.1, 0.8)):
            p = [t[0][k] * a + t[1][k] * b + t[2][k] * (1 - a - b) for k in range(3)]
            if box[0] + 0.01 < p[0] < box[1] - 0.01 and box[2] + 0.06 < p[1] < box[3] - 0.01 and box[4] + 0.01 < p[2] < box[5] - 0.01:
                return True
    return False


def test_two_houses_on_one_block_fill_it_and_every_way_in_is_open(tmp_path):
    # a block 6 by 12 (x 2..7, z 1..12) with two passages of walked cells nobody reaches, and a way in by arrow on each side of each half
    rows = ['..........']
    rows += ['..XXXXXX..'] * 12
    rows.append('..........')
    rows[5] = '..XX..XX..'
    rows[10] = '..XX..XX..'
    warps = {(1, 4): 0x62, (8, 4): 0x63, (1, 11): 0x62, (8, 11): 0x63}
    fm = _map(rows, warps)
    north = _glb(tmp_path / 'a.glb', _house(1.7, 7.2, 0.6, 6.6))
    south = _glb(tmp_path / 'b.glb', _house(1.6, 7.8, 8.6, 12.2))      # (deep enough to take its half at the 1.4 ceiling)
    houses = [dict(path=north, entries=[_entry([(1, 4)]), _entry([(8, 4)])], doors=[]),
              dict(path=south, entries=[_entry([(1, 11)]), _entry([(8, 11)])], doors=[])]
    cells, fitted = block_fit.run('made_up', fm, houses, log=lambda *a: None)
    want = {(x, z) for x in range(2, 8) for z in range(1, 13)}
    assert want <= cells, 'every cell of the block, the passages too, is the buildings\' and no fill\'s'
    assert fitted == houses
    a, b = _walls(north), _walls(south)
    assert abs(a[0] - 1.5) < 0.1 and abs(a[1] - 7.5) < 0.1 and abs(b[1] - 7.5) < 0.1, (a, b)
    assert abs(a[2] - 0.5) < 0.1 and abs(b[3] - 12.5) < 0.1 and abs(a[3] - b[2]) < 0.1, f'the two share the block with no gap: {a} {b}'
    for path, entries in ((north, houses[0]['entries']), (south, houses[1]['entries'])):
        for e in entries:
            face, side, width = block_fit.faces(fm, e)
            box = block_fit.door_box(face, side, width)
            tris = [t for t in block_fit.read_tris(path) if not all(abs(v[0] - face[0]) > 0.75 for v in t)]
            solid = [t for t in tris if not _is_pocket(t, face, side)]
            assert not _in_box(solid, box), f'nothing of the building stands in the doorway at {face}'
            assert any(_is_pocket(t, face, side) for t in tris), f'a dark pocket behind the doorway at {face}'


def _is_pocket(t, face, side):
    """The pocket's own quads: within its depth and half a cell of the face's middle, no higher than the door."""
    return all(-0.01 <= (v[0] - face[0]) * side[0] + (v[2] - face[1]) * side[1] <= block_fit.POCKET_DEEP + 0.01
               and abs((v[0] - face[0]) * side[1] - (v[2] - face[1]) * side[0]) <= 0.51 and v[1] <= block_fit.DOOR_HIGH + 0.01 for v in t)


def test_a_house_that_already_fits_its_block_is_the_models_own(tmp_path):
    fm = _map(['.......', '.XXXXX.', '.XXXXX.', '.XXXXX.', '.......'])
    path = _glb(tmp_path / 'fits.glb', _house(0.6, 5.4, 0.6, 3.4))
    before = open(path, 'rb').read()
    door = dict(cells=[(3, 3)], at=(3, 3), kind='house', map='inside')
    cells, fitted = block_fit.run('made_up', fm, [dict(path=path, entries=[door], doors=[(3.0, 3.5)])], log=lambda *a: None)
    assert fitted == [] and open(path, 'rb').read() == before
    assert (3, 2) in cells


def _row(bays, width, x0, z0, z1):
    """A row of `bays` equal bays with a pillar 0.03 proud at each bay's two sides."""
    x1 = x0 + bays * width
    quads = _house(x0, x1, z0, z1)
    for k in range(bays + 1):
        p = x0 + k * width
        quads.append(_front(max(x0, p - 0.25), min(x1, p + 0.25), z1 + 0.03))
    return quads


def test_a_row_is_cut_to_whole_bays_and_its_doorway_is_clear(tmp_path):
    # four bays 2.5 wide on a block 5 wide, its door in the middle: the middle of the fitted row is a pillar pair
    fm = _map(['.......', '.XXXXX.', '.XXXXX.', '.XXXXX.', '.......'])
    path = _glb(tmp_path / 'row.glb', _row(4, 2.5, 0.0, 0.5, 3.4))
    door = dict(cells=[(3, 3)], at=(3, 3), kind='house', map='inside')
    said = []
    block_fit.run('made_up', fm, [dict(path=path, entries=[door], doors=[])], log=said.append)
    w = _walls(path)
    assert abs(w[0] - 0.5) < 0.25 and abs(w[1] - 5.5) < 0.25, (w, said)
    assert any('cut at' in s for s in said), said
    face, side, width = block_fit.faces(fm, door)
    tris = [t for t in block_fit.read_tris(path) if not _is_pocket(t, face, side)]
    assert not _in_box(tris, block_fit.door_box(face, side, width)), 'no pillar stands before the door'


def test_houses_cut_out_of_a_row_are_closed_and_leave_no_gap(tmp_path):
    # Celadon's row (walls 31.85..39.56, 39.12..44.78, 45.69..51.2 on one blocked row, x 34..51): one looked in at x 38.8..39.25 and through at 44.78..45.69
    rows = ['.' * 54] + ['.' * 34 + 'X' * 18 + '..'] * 4 + ['.' * 54]
    fm = _map(rows)
    spans = ((31.85, 39.56, False), (39.12, 44.78, True), (45.69, 51.2, True))
    doors = (37, 41, 49)
    houses = []
    for n, ((x0, x1, east), dx) in enumerate(zip(spans, doors)):
        path = _glb(tmp_path / f'{n}.glb', _house(x0, x1, 0.8, 4.4, east=east))
        houses.append(dict(path=path, entries=[dict(cells=[(dx, 4)], at=(dx, 4), kind='house', map=str(n))], doors=[]))
    block_fit.run('made_up', fm, houses, log=lambda *a: None)
    boxes = [_walls(h['path']) for h in houses]
    assert abs(boxes[0][0] - 33.5) < 0.1 and abs(boxes[2][1] - 51.5) < 0.1, boxes
    for a, b in zip(boxes, boxes[1:]):
        assert b[0] - a[1] < 0.05, f'no gap between two buildings on one block: {boxes}'
    for h, box in zip(houses, boxes):
        tris = block_fit.read_tris(h['path'])
        for x in (box[0], box[1]):
            assert block_fit.end_walled(tris, x, box, 2.0) > 0.9, f'the end at {x:.2f} of {h["path"]} is walled'


def test_the_importer_hands_the_step_its_placed_buildings():
    import import_letsgo_field as F
    fm = _map(['.......', '.XXXXX.', '.XXXXX.', '.XXXXX.', '.......'])
    own = dict(cells=[(2, 3)], at=(2.0, 3.0), kind='house', map='a')
    shared = dict(cells=[(4, 3)], at=(4.0, 3.0), kind='house', map='b')
    cave = dict(cells=[(3, 1)], at=(3.0, 1.0), kind='cave', map='c')
    pl = dict(src=(10.0, 20.0), dst=(2.0, 3.5), scale=1.0, keep={'door'})
    parts = [dict(kind='door', key='door', centre=(12.0, 20.0))]
    houses = F.block_houses([own, shared, cave], {(2.0, 3.0): 'x_0.glb'}, {(2.0, 3.0): (pl, {}, {})}, {(2.0, 3.0): {(2, 3), (4, 3)}}, lambda rec, d: parts)
    assert [h['path'] for h in houses] == ['x_0.glb']
    assert houses[0]['entries'] == [own, shared], 'a way in drawn by the building is its own; a cave is none of a block'
    assert (4.0, 3.5) in houses[0]['doors']


def test_an_arrow_warp_beside_a_building_is_one_of_its_ways_in():
    import import_letsgo_field as F
    own = dict(cells=[(2, 3)], at=(2.0, 3.0), kind='house', map='a')
    arrow = dict(cells=[(6, 2)], at=(6.0, 2.0), kind='gate', map='b', arrow='left', step=(-1, 0))
    pl = dict(src=(0.0, 0.0), dst=(2.0, 3.5), scale=1.0, keep=set())
    houses = F.block_houses([own, arrow], {(2.0, 3.0): 'x_0.glb'}, {(2.0, 3.0): (pl, {}, {})}, {(2.0, 3.0): {(2, 2), (5, 2)}}, lambda rec, d: [])
    assert houses[0]['entries'] == [own, arrow], 'the walked cell stands before the building: the cell the arrow points into is under it'


def test_the_leaf_of_a_fitted_building_stands_at_the_entry():
    import import_letsgo_field as F
    pl = dict(src=(10.0, 20.0), dst=(3.0, 3.0), scale=0.8, axis=None, dy=0.0, keep=set())
    door = dict(node='town_door01', centre=(11.0, 20.0))
    moved = block_fit.leaf_place(pl, door, (1.25, 0.9, -1.0, 0.4), (4.0, 3.5))
    rec = dict(name='town', root=(10.0, 20.0, 0.01))
    (_, _, groot, _, fit, _), = F.panel_jobs([(moved, rec, dict(at=(4.0, 3.0), cells=[(4, 3)]), door)])
    ux = (door['centre'][0] - rec['root'][0]) / F.SCALE
    sx = (moved['src'][0] - rec['root'][0]) / F.SCALE
    at = groot[0] + groot[2] * (sx + fit[0] * (ux - sx)) if fit else groot[0] + groot[2] * ux
    assert abs(at - 4.0) < 1e-6, at
    assert pl['axis'] is None, 'the building keeps its own placement'


def test_a_back_way_in_with_no_block_round_it_still_opens_the_house_on_its_face(tmp_path):
    # an arrow warp walks south into a house that ends one cell short of it (BUILDING-BACKS-1221's case): no building metatile, so no block
    fm = _map(['.......', '.......', '.......', '.XXXXX.', '.XXXXX.', '.......'], {(3, 1): 0x65})
    path = _glb(tmp_path / 'short.glb', _house(1.0, 5.0, 2.4, 4.4))
    back = dict(cells=[(3, 1)], at=(3, 1), kind='house', map='inside', arrow='down')
    cells, fitted = block_fit.run('made_up', fm, [dict(path=path, entries=[back], doors=[])], log=lambda *a: None, ours=set())
    face, side, width = block_fit.faces(fm, back)
    assert face == (3.0, 1.5) and side == (0, 1)
    assert cells == set() and [h['path'] for h in fitted] == [path]
    tris = block_fit.read_tris(path)
    assert abs(_walls(path)[2] - 1.5) < 0.05, 'the house is carried to the face the arrow walks into'
    assert any(_is_pocket(t, face, side) for t in tris)
    assert not _in_box([t for t in tris if not _is_pocket(t, face, side)], block_fit.door_box(face, side, width))


def test_a_doorway_that_is_not_drawn_is_none():
    import import_letsgo_field as F
    fm = _map(['.......', '.XXXXX.', '.XXXXX.', '.......'], {(3, 0): 0x65})
    back = dict(cells=[(3, 0)], at=(3, 0), kind='house', map='a', arrow='down', step=(0, 1))
    pl = dict(src=(0.0, 0.0), dst=(3.0, 0.5), scale=1.0, keep=set())
    for door in (dict(node='town_door01', parts=[('g', 1)], opening='up', centre=(0.0, 0.0)),      # a donor: its door is left out
                 dict(node='town_door01', parts=[], opening='down', centre=(0.0, 0.0), turned=True),      # a harbour house: its back to the way in
                 dict(node=F.world_fit.MADE_FRONT + '1', parts=[], opening='up', centre=(0.0, 0.0))):      # the middle of a blank front
        houses = F.block_houses([back], {(3, 0): 'x.glb'}, {(3, 0): (pl, {}, door)}, {(3, 0): set()}, lambda rec, d: [],
                                turned=lambda e, d: bool(d.get('turned')))
        assert houses[0]['doors'] == [], door


def test_a_way_in_with_no_building_of_its_own_is_opened_on_its_blocks_house(tmp_path):
    # a row of two FireRed houses drawn as one block 8 wide; Let's Go has one house, over the left half
    fm = _map(['..........', '.XXXXXXXX.', '.XXXXXXXX.', '.XXXXXXXX.', '..........'])
    path = _glb(tmp_path / 'left.glb', _house(0.6, 6.4, 0.6, 3.4))
    own = dict(cells=[(2, 3)], at=(2, 3), kind='house', map='a')
    other = dict(cells=[(7, 3)], at=(7, 3), kind='house', map='b')
    houses = [dict(path=path, entries=[own], doors=[(2.0, 3.5)])]
    block_fit.run('made_up', fm, houses, log=lambda *a: None, unhoused=[other])
    assert houses[0]['entries'] == [own, other]
    assert abs(_walls(path)[1] - 8.5) < 0.05, 'the house stands on the whole block'
    face, side, width = block_fit.faces(fm, other)
    assert any(_is_pocket(t, face, side) for t in block_fit.read_tris(path))


def test_a_block_mate_places_no_building_of_its_own():
    import import_letsgo_field as F
    fm = _map(['..........', '.XXXX..XX.', '.XXXX..XX.', '..........'])
    own = dict(cells=[(1, 2)], at=(1, 2), kind='house', map='a')
    mate = dict(cells=[(4, 2)], at=(4, 2), kind='house', map='b')
    apart = dict(cells=[(7, 2)], at=(7, 2), kind='house', map='c')
    owned = {(1, 2): None}
    assert F.block_mate(fm, mate, [own, mate, apart], owned, None) == own
    assert F.block_mate(fm, apart, [own, mate, apart], owned, None) is None
    assert F.block_mate(fm, own, [own, mate, apart], owned, None) is None, 'the one with the building places it'


def test_the_blocks_leaf_is_the_towns_house_door_at_the_face():
    import import_letsgo_field as F
    pl = dict(src=(10.0, 20.0), dst=(3.0, 3.0), scale=0.8, axis=(1.2, 0.9), dy=0.5, keep=set())
    moved, door = block_fit.town_leaf(pl, (4.0, 3.5), 0.2)
    assert door['leaf'] and door['opening'] == 'down' and door['node'].startswith(F.world_fit.MADE_FRONT)
    assert moved['dst'] == (4.0, 3.5) and moved['src'] == door['centre'] and moved['axis'] is None
    assert abs(moved['scale'] * door['foot'] + moved['dy'] - 0.2) < 1e-9, 'its foot on the ground at the face'


def _named(path, name):
    """The triangles (in tiles) of the meshes wearing the material `name`."""
    j, blob = scene_ground._read(path)
    out = []
    for mesh in j['meshes']:
        for prim in mesh['primitives']:
            if j['materials'][prim['material']].get('name') != name:
                continue
            pos = block_fit.scene_fit._accessor(j, bytes(blob), prim['attributes']['POSITION'])
            idx = [i[0] for i in block_fit.scene_fit._accessor(j, bytes(blob), prim['indices'])]
            out += [[tuple(c * 0.01 for c in pos[i]) for i in idx[t:t + 3]] for t in range(0, len(idx) - 2, 3)]
    return out


def test_a_frame_stands_round_the_way_in_and_not_in_it(tmp_path):
    path = _glb(tmp_path / 'h.glb', _house(0.0, 6.0, 0.0, 4.0))
    block_fit.open_way(path, (3.0, 4.0), (0, -1), 1)
    frame = _named(path, 'door_frame')
    assert frame, 'a way in is framed'
    xs = [v[0] for t in frame for v in t]
    assert min(xs) < 2.5 and max(xs) > 3.5 and max(v[1] for t in frame for v in t) > block_fit.DOOR_HIGH
    assert not _in_box(frame, block_fit.door_box((3.0, 4.0), (0, -1), 1))


def _gapped(path, gap=(3.0, 4.0)):
    """A house whose front is open from the floor to the roof over `gap`."""
    quads = [_front(0.0, gap[0], 4.0), _front(gap[1], 6.0, 4.0), _front(0.0, 6.0, 0.0)[::-1], _end(6.0, 0.0, 4.0), _end(0.0, 0.0, 4.0, east=False)]
    return _glb(path, quads)


def _walled_at(path, x, y=0.8, z=4.0):
    tris = [t for t in block_fit.read_tris(path) if all(abs(v[2] - z) < 0.3 for v in t)]
    return any(block_fit._covers([(0, v[1], v[0]) for v in t], x, y) for t in tris)


def test_an_open_hall_no_entry_uses_is_closed_with_the_bay_beside_it(tmp_path):
    path = _gapped(tmp_path / 'g.glb')
    assert not _walled_at(path, 3.5)
    assert block_fit.close_halls(path, [], log=lambda *a: None) == 1
    assert _walled_at(path, 3.5) and _walled_at(path, 3.1) and _walled_at(path, 3.9)
    used = _gapped(tmp_path / 'u.glb')
    assert block_fit.close_halls(used, [((3.5, 4.0), (0, -1), 1)], log=lambda *a: None) == 0 and not _walled_at(used, 3.5)


def test_the_forest_gates_pocket_stands_in_the_wall_and_nothing_dark_before_it(tmp_path):
    # gate-door-black-slab (BUG-45096817, D-1368): the gate's wall stands half a cell behind the face of the warp's cell, under a roof that reaches the face; the warp is
    # one cell, walked into northward. A pocket set at the face stands out before the wall as a black slab.
    quads = _house(0.0, 6.0, 0.0, 3.5) + [[(0, 2, 4.0), (6, 2, 4.0), (6, 2, 3.5), (0, 2, 3.5)]]
    path = _glb(tmp_path / 'gate.glb', quads)
    face, side = (3.0, 4.0), (0, -1)
    block_fit.open_way(path, face, side, 1)
    dark = _named(path, 'dark_inside')
    assert dark and max(v[2] for t in dark for v in t) <= 3.5 + 0.01, 'nothing dark in front of the wall'
    xs = [v[0] for t in dark for v in t]
    assert abs(min(xs) - 2.5) < 0.01 and abs(max(xs) - 3.5) < 0.01, 'one cell wide'
    assert max(v[2] for t in _named(path, 'door_frame') for v in t) <= 3.5 + 0.05


def test_the_pocket_is_drawn_only_from_the_side_one_goes_in_by(tmp_path):
    # Route 12's gate (BUG-2601b098): the camera behind RED, stepping out southward, looks at the pocket from inside the house: the cut takes the wall, and the
    # pocket's back stood before RED. Its quads face the opening and are drawn on that side only; the back of the wall is not a black box.
    path = _glb(tmp_path / 'gate.glb', _house(0.0, 6.0, 0.0, 4.0))
    face, side = (3.0, 4.0), (0, -1)
    block_fit.open_way(path, face, side, 1)
    j, _ = scene_ground._read(path)
    assert not next(m for m in j['materials'] if m['name'] == 'dark_inside').get('doubleSided'), 'one side only'
    middle = (3.0, block_fit.DOOR_HIGH / 2.0, 4.0 - block_fit.POCKET_DEEP / 2.0)
    for t in _named(path, 'dark_inside'):
        n = block_fit._normal(t)
        at = [sum(v[k] for v in t) / 3.0 for k in range(3)]
        assert sum(n[k] * (middle[k] - at[k]) for k in range(3)) > 0, f'faces into the pocket: {t}'


def test_a_block_cell_the_model_does_not_cover_takes_no_rock(tmp_path):
    """mounds-in-buildings (BUG-d4e4501a, Viridian's Mart): the front left corner of its block was under half covered and drawn with a metatile the map lists as
    stone, so the fill stood a rock there. Every cell of a block is the building's, whatever its model covers, and the importer takes them out before it fills."""
    import inspect
    import import_letsgo_field as F
    fm = _map(['........', '..XXXX..', '..XXXX..', '..XXXX..', '........'])
    path = _glb(tmp_path / 'mart.glb', _house(3.0, 5.0, 1.0, 3.6))      # drawn two cells wide on a block four wide
    way_in = _entry([(4, 3)])
    cells, _ = block_fit.run('made_up', fm, [dict(path=path, entries=[way_in], doors=[])], log=lambda *a: None)
    assert {(x, z) for x in range(2, 6) for z in range(1, 4)} <= cells, sorted(cells)
    src = inspect.getsource(F)
    taken = src.index('doorless |= blocked')
    assert taken < src.index("heights['cover'][z][x] = 1.0      # doorless-houses", taken) < src.index("heights['fill'] = area_rules.cave_fill_left(cave, area_rules.fill(", taken)


def test_a_gate_house_south_of_a_three_cell_way_out_fills_its_block_and_is_open_at_all_three(tmp_path):
    """safari-center-tan-sheet, safari-door-rec-133 (BUG-bab8a30e, BUG-da09eb6a): the Safari gate house, turned past its way out (area_rules.past_the_warp),
    stands on the eight by five cells FireRed roofs there; its doorway is cut over all three cells of the way out, and its dark is seen only from the north."""
    fm = _map(['..........'] * 2 + ['.XXXXXXXX.'] * 5 + ['..........'], {(x, 1): 0x65 for x in (4, 5, 6)})
    path = _glb(tmp_path / 'gate.glb', _house(2.0, 8.0, 1.6, 5.4))
    way_out = _entry([(4, 1), (5, 1), (6, 1)])
    face, side, width = block_fit.faces(fm, way_out)
    assert (face, side, width) == ((5.0, 1.5), (0, 1), 3)
    cells, _ = block_fit.run('made_up', fm, [dict(path=path, entries=[way_out], doors=[])], log=lambda *a: None)
    assert {(x, z) for x in range(1, 9) for z in range(2, 7)} <= cells
    box = block_fit.door_box(face, side, width)
    tris = block_fit.read_tris(path)
    dark = _named(path, 'dark_inside')
    xs = [v[0] for t in dark for v in t]
    assert abs(min(xs) - 3.5) < 0.01 and abs(max(xs) - 6.5) < 0.01, 'dark behind all three cells and no wider'
    j, _ = scene_ground._read(path)
    assert not next(m for m in j['materials'] if m['name'] == 'dark_inside').get('doubleSided'), 'seen only from the side one goes in by, never from the camera behind it'
    frame_and_pocket = [t for n in ('dark_inside', 'door_frame') for t in _named(path, n)]
    assert not _in_box([t for t in tris if t not in frame_and_pocket], box), 'nothing of the house stands in any of the three cells'
    w = _walls(path)
    assert abs(w[0] - 0.5) < 0.2 and abs(w[1] - 8.5) < 0.2 and abs(w[2] - 1.5) < 0.2 and abs(w[3] - 6.5) < 0.2, w


def _cells(rows):
    """The cells of measured rows {z: (x0, x1) | [x, ...]}."""
    return {(x, z) for z, r in rows.items() for x in (range(r[0], r[1] + 1) if isinstance(r, tuple) else r)}


def test_a_block_that_is_no_rectangle_takes_the_rectangle_behind_its_way_in():
    """Measured on FireRed's cells: Bill's house (route25) joins the cliff rows at the map's top, Five Island's house a wall of rows, Pewter's gym has its door in a
    recess three cells wide: the outline of the block put each building rows from its door."""
    R = lambda *runs: [x for a, b in runs for x in range(a, b + 1)]
    bills = _cells({0: R((0, 71)), 1: R((0, 42), (49, 53), (62, 71)), 2: R((0, 11), (49, 53), (62, 71)), 3: R((48, 53), (66, 71)), 4: R((48, 53), (66, 71)),
                    5: R((66, 71)), 6: R((67, 71)), 7: R((69, 71))})
    way = ((51.0, 4.5), (0, -1), 1)
    got = block_fit.target_box(bills, [way])
    assert got == (48.5, 53.5, -0.5, 4.5) and block_fit._on_edge(got, way[0], way[1]), got
    five = _cells({**{z: R((10, 21)) for z in (2, 3, 4, 5)}, 6: R((10, 21), (23, 23)), 7: R((10, 10), (21, 23)), 8: R((10, 10), (20, 23)),
                   9: R((10, 10), (14, 15), (21, 23)), 10: R((15, 15), (23, 23)), 11: R((15, 23))})
    assert block_fit.target_box(five, [((22.0, 9.5), (0, -1), 1)]) == (20.5, 23.5, 6.5, 9.5)
    gym = _cells({13: (12, 18), 14: (12, 18), 15: (12, 18), 16: (14, 16)})
    assert block_fit.target_box(gym, [((15.0, 16.5), (0, -1), 1)]) is None, 'a door in a recess: the gym is not squeezed to the recess'
    plain = _cells({z: (2, 6) for z in (1, 2, 3)})
    assert block_fit.target_box(plain, [((4.0, 3.5), (0, -1), 1)]) == (1.5, 6.5, 0.5, 3.5)


def test_every_blocks_box_on_every_map_holds_its_way_in_and_no_walked_cell():
    import json
    import os
    import pytest
    import game_data
    path = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    world = json.load(open(path, encoding='utf-8'))
    world = world.get('maps', world)
    seen = 0
    for m in (world.values() if isinstance(world, dict) else world):
        if m.get('indoor'):
            continue
        for w in m.get('warps', []):
            e = dict(at=w['at'], cells=[tuple(w['at'])], kind='house')
            x, z = w['at']
            if not (0 <= z < len(m['tiles']) and 0 <= x < len(m['tiles'][0])):
                continue
            block = block_fit.building_block(m, e)
            way = block_fit.faces(m, e)
            box = block_fit.target_box(block, [way]) if block else None
            if box is None:
                continue
            seen += 1
            cells = {(a, b) for a in range(int(box[0] + 0.5), int(box[1] + 0.5)) for b in range(int(box[2] + 0.5), int(box[3] + 0.5))}
            assert cells <= block, (m['id'], w['at'], box, sorted(cells - block)[:5])
            assert block_fit._on_edge(box, way[0], way[1]), (m['id'], w['at'], box, way)
    assert seen > 100, seen


def test_a_house_on_a_hill_is_opened_at_its_own_ground(tmp_path):
    """Cerulean's houses stand on ground 9.4: the doorway was cut, its dark and frame drawn, at height 0 and the wall stayed whole across the way in."""
    quads = [[(x, y + 9.4, z) for x, y, z in q] for q in _house(2.0, 6.0, 0.5, 3.5)]
    path = _glb(tmp_path / 'h.glb', quads)
    block_fit.open_way(path, (4.0, 3.5), (0, -1), 1, floor=9.4)
    tris = block_fit.read_tris(path)
    box = block_fit.door_box((4.0, 3.5), (0, -1), 1, floor=9.4)
    assert min(v[1] for t in tris for v in t) >= 9.4 - 0.06, 'nothing of the way in is drawn under the ground'
    assert not _in_box([t for t in tris if block_fit._normal(t) and abs(block_fit._normal(t)[2]) > 0.9 and abs(t[0][2] - 3.5) < 0.01], box), 'the front is cut'
    assert block_fit.end_walled(tris, 6.0, block_fit.walls_box(tris), 11.4, 9.4) > 0.9


def test_the_ground_and_the_cut_read_a_fitted_building_where_it_stands():
    import import_letsgo_field as F
    pl = dict(src=(10.0, 20.0), dst=(2.0, 3.5), scale=1.0, axis=None, cut=[(1, 1)])
    jobs = [(pl, {}, dict(at=(2, 3)), {}), (dict(pl), {}, dict(at=(9, 9)), {})]
    cuts = [({}, '/o/a_0.glb', [(1, 1)], {}, 'x'), ({}, '/o/a_1.glb', [(2, 2)], {}, 'y')]
    refitted = [dict(path='/o/a_0.glb', stretch=(0.5, 1.0, 1.0, 0.0), entries=[dict(at=(2, 3))])]
    got, left = F.fitted_jobs(jobs, cuts, refitted)
    assert got[0][0]['dst'] == (2.0, 3.5) and got[0][0]['axis'] == (0.5, 1.0) and got[1][0]['axis'] is None
    assert [c[1] for c in left] == ['/o/a_1.glb']


def test_a_house_too_wide_for_its_box_gives_way_to_a_narrower_one_or_is_cut_down(tmp_path):
    """Three Island and Safari Zone, measured: walls 11.4 and 12.6 wide on blocks of 4 and 6 cells: at 0.66 they stood on walked cells."""
    fm = _map(['............', '....XXXX....', '....XXXX....', '....XXXX....', '............'])
    path = _glb(tmp_path / 'h.glb', _house(0.0, 11.4, 0.5, 3.5))
    entry = _entry([(5, 3)])
    entry['kind'] = 'house'
    said = []
    before = open(path, 'rb').read()
    block_fit.run('m', fm, [dict(path=path, entries=[entry], doors=[])], log=said.append)
    assert any('REPORT' in s and 'h.glb is wider than its box' in s for s in said), said
    have = _walls(path)
    assert 3.4 <= have[0] and have[1] <= 8.6, ('cut down to its block, never hanging over the walked cells', have)
    tris = block_fit.read_tris(path)
    assert min(block_fit.end_walled(tris, x, block_fit.walls_box(tris), 1.0) for x in have[:2]) >= block_fit.END_SHARE, 'both end walls stay'
    assert any('cut out of its middle along x' in s for s in said), said
    open(path, 'wb').write(before)

    def narrower(h, box):
        _glb(h['path'], _house(3.5, 7.5, 0.5, 3.5))
        return True
    block_fit.run('m', fm, [dict(path=path, entries=[entry], doors=[])], log=lambda s: None, narrower=narrower)
    x0, x1 = _walls(path)[:2]
    assert 3.4 <= x0 and x1 <= 7.6, (x0, x1)


def test_a_doorless_house_joined_to_a_wide_model_is_still_built():
    """Celadon's shop row, FireRed's own map: the placed houses' models covered the doorless houses at x 32..35 and 44..47, so none was built and the fit left a
    gap between houses FireRed joins and an end one saw into."""
    import json
    import os
    import pytest
    import doorless_houses
    import game_data
    import import_letsgo_field as imp
    import world_fit
    path = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    maps = {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}
    fm = maps['celadon']
    entries = world_fit.entries(fm, maps)
    covers = {at: {(x, z) for x in range(x0, x1 + 1) for z in range(26, 30)} for at, x0, x1 in (((37, 29), 32, 39), ((41, 29), 39, 45), ((49, 29), 46, 51))}
    joined = {(32, 35, 26, 29), (44, 47, 26, 29)}
    taken = set().union(*covers.values())
    assert not joined & set(doorless_houses.blocks(fm, entries, taken)), 'the models as they stand hide them'
    kept = block_fit.cells_kept(fm, entries, covers, ours=imp._block_tiles(maps))
    assert joined <= set(doorless_houses.blocks(fm, entries, kept)), sorted(taken - kept)[:8]


def test_every_houses_scale_on_every_map_lies_between_the_floor_and_the_ceiling(monkeypatch):
    """Owner's look: a house squeezed to 0.16 or 0.3 of its depth is a wrong picture. Every doorless block and every door's block of every map, against a wide
    house (8 x 4) and a small one (3 x 2)."""
    import json
    import os
    import pytest
    import doorless_houses
    import game_data
    import import_letsgo_field as imp
    import world_fit
    path = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    maps = {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}
    size = []
    monkeypatch.setattr(imp, 'building_parts', lambda models, rec, d: [dict(key=1, tris=[('wall', ((0.0, 0.0, 0.0), (size[-1][0], 1.0, 0.0), (size[-1][0], 1.0, size[-1][1])))])])
    monkeypatch.setattr(imp, 'building_of', lambda models, rec, d: {1})
    monkeypatch.setattr(imp.world_fit, 'door_face', lambda d: (size[-1][0] / 2, size[-1][1]))
    monkeypatch.setattr(imp.area_rules, 'placed_cells', lambda *a, **k: ([], 0.0))
    seen = 0
    for mid, fm in maps.items():
        if fm.get('indoor'):
            continue
        entries = [e for e in world_fit.entries(fm, maps) if e['kind'] != 'cave']
        boxes = [(x0 - 0.5, x1 + 0.5, z0 - 0.5, z1 + 0.5) for x0, x1, z0, z1 in doorless_houses.blocks(fm, entries)]
        for e in entries:
            block = block_fit.building_block(fm, e, entries)
            box = block and block_fit.target_box(block, [block_fit.faces(fm, e)])
            if box:
                boxes.append(box)
        for box in boxes:
            share = (int(box[0] + 0.5), int(box[1] - 0.5), int(box[2] + 0.5), int(box[3] - 0.5))
            for w, d in ((8.0, 4.0), (3.0, 2.0)):
                size.append((w, d))
                got = imp.doorless_copy(None, ({}, dict(opening='down')), dict(cells=[(0, 0)], doorless=share), fm, None)
                for k in (*got['axis'], *block_fit.scales((0.0, w, 0.0, d), box)):
                    assert block_fit.SCALE_MIN <= k <= block_fit.SCALE_MAX, (mid, box, w, d, k)
                assert (w * got['axis'][0] - got.get('slice', (0, 0))[0]) <= share[1] - share[0] + 1 + 1e-6, (mid, box, got)
                seen += 1
    assert seen > 100 and (block_fit.SCALE_MIN, block_fit.SCALE_MAX) == (0.7, 1.4)


def test_every_doorless_block_of_every_map_is_filled_to_its_back_row(monkeypatch, tmp_path):
    """saffron-blocks-behind (BUG-ea42e471): west of Silph Co. FireRed's two big houses reach back to row 26; a house stopped short of it and the row stood
    as tan filler blocks. Every doorless block of every map takes the town's widest house (a row of 16.7 x 10) and is filled from its front to its back row."""
    import json
    import os
    import pytest
    import doorless_houses
    import game_data
    import import_letsgo_field as imp
    import world_fit
    path = game_data.data_file('world.json', os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
    if not os.path.exists(path):
        pytest.skip('no world.json made here')
    maps = {m['id']: m for m in json.load(open(path, encoding='utf-8'))['maps']}
    w, d = 16.7, 10.0
    monkeypatch.setattr(imp, 'building_parts', lambda models, rec, door: [dict(key=1, tris=[('wall', ((0.0, 0.0, 0.0), (w, 1.0, 0.0), (w, 1.0, d)))])])
    monkeypatch.setattr(imp, 'building_of', lambda models, rec, door: {1})
    monkeypatch.setattr(imp.world_fit, 'door_face', lambda door: (w / 2, d))
    monkeypatch.setattr(imp.area_rules, 'placed_cells', lambda *a, **k: ([], 0.0))
    seen = []
    for mid, fm in maps.items():
        if fm.get('indoor'):
            continue
        for x0, x1, z0, z1 in doorless_houses.blocks(fm, [e for e in world_fit.entries(fm, maps) if e['kind'] != 'cave']):
            got = imp.doorless_copy(None, ({}, dict(opening='down')), dict(cells=[(0, 0)], doorless=(x0, x1, z0, z1)), fm, None)
            ax, az = got['axis']
            x, z = got['dst']
            made = _glb(tmp_path / f'{mid}_{x0}_{z0}.glb', _house(x - w * ax / 2, x + w * ax / 2, z - d * az, z))
            if got.get('slice'):
                imp.cut_to_block(made, got)
            left, right, back, front = _walls(made)
            assert back <= z0 - 0.5 + 0.05 and front >= z1 + 0.45 and right - left <= x1 - x0 + 1.05, (mid, (x0, x1, z0, z1), (left, right, back, front))
            seen.append((mid, (x0, x1, z0, z1)))
    assert ('saffron', (19, 23, 26, 30)) in seen and ('saffron', (24, 28, 26, 30)) in seen and len(seen) > 30, len(seen)


def test_a_placement_too_big_for_its_block_loses_a_slice_and_keeps_its_front(tmp_path):
    import import_letsgo_field as imp
    path = _glb(tmp_path / 'c.glb', _house(0.0, 8.0, 0.0, 4.0))
    imp.cut_to_block(path, dict(slice=(2.0, 1.0), dst=(4.0, 4.0)))
    x0, x1, z0, z1 = _walls(path)
    assert abs(x0 - 1.0) < 0.05 and abs(x1 - 7.0) < 0.05 and abs(z1 - 4.0) < 0.05 and abs(z0 - 1.0) < 0.05, (x0, x1, z0, z1)


def test_a_gates_walked_corners_step_out_of_its_body_and_the_roof_stays(tmp_path):
    """Route 12's gate: the box from door to door takes in the two walked cells beside the north door's recess. No wall stands on them; the roof stays over them,
    and the notch is walled."""
    fm = _map(['.......', '..XXX..'] + ['.XXXXX.'] * 4 + ['.XX.XX.'], {(3, 1): 0x65})
    path = _glb(tmp_path / 'gate.glb', _house(1.0, 5.0, 1.0, 5.0))
    block_fit.run('made_up', fm, [dict(path=path, entries=[_entry([(3, 1)]), _entry([(3, 5)])], doors=[])], log=lambda *a: None)
    tris = block_fit.read_tris(path)
    for x in (1, 5):
        assert not _in_box(tris, (x - 0.5, x + 0.5, -0.1, 1.95, 0.5, 1.5)), 'no body on the walked corner (%d, 1)' % x
        assert any(all(abs(v[1] - 2.0) < 0.05 for v in t) and _in_box(tris, (x - 0.5, x + 0.5, 1.9, 2.2, 0.4, 1.6)) for t in tris), 'the roof over it'
        inner = x + 0.5 if x == 1 else x - 0.5
        assert any(all(abs(v[0] - inner) < 0.02 for v in t) and all(0.45 < v[2] < 1.55 for v in t) for t in tris), 'the notch is walled'
