import json
import os
import struct
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import float_census  # noqa: E402
import gf2glb  # noqa: E402
import scenery_kinds  # noqa: E402
import standing_glb  # noqa: E402

TRUNK = 'area02_tree2_tree_miki'          # Route 1's trunk (FieldObjectShader) and crown (FieldTreeShader05)
CROWN = 'tree002_newsha'


def pieces(tris, owner=None):
    """standing_pieces over triangles given by their corners' places (the census's way: a vertex is its place)."""
    return scenery_kinds.standing_pieces([(m, s, t) for m, s, t in tris], lambda v: v, owner)


def test_a_tree_stands_on_its_trunk_and_the_crown_hangs_from_the_trunk_it_belongs_to():
    trunk = [(TRUNK, 'FieldObjectShader', ((2.0, 0.5, 3.0), (2.2, 0.5, 3.0), (2.0, 2.0, 3.0))),
             (TRUNK, 'FieldObjectShader', ((2.2, 0.5, 3.0), (2.2, 2.0, 3.0), (2.0, 2.0, 3.0)))]
    far = [(TRUNK, 'FieldObjectShader', ((9.0, 0.0, 3.0), (9.2, 0.0, 3.0), (9.0, 2.0, 3.0)))]
    crown = [(CROWN, 'FieldTreeShader05', ((1.5, 0.1, 2.5), (2.5, 0.1, 2.5), (2.0, 3.0, 3.5)))]      # a card hanging lower than the trunk's foot
    owner = {v: (2.0, 0.5, 3.0) for v in crown[0][2]}                                                 # tree_crowns.owners' answer
    got = pieces(trunk + far + crown, owner)
    assert [(p['kind'], p['foot'], p['follows']) for p in got] == [('tree', (2.0, 0.5, 3.0), None), ('tree', (9.0, 0.0, 3.0), None),
                                                                     ('tree', None, 0)], 'the crown hangs from its own trunk'
    owner = {v: (9.0, 0.0, 3.0) for v in crown[0][2]}
    assert pieces(trunk + far + crown, owner)[2]['follows'] == 1, 'never from the nearest: from the one tree_crowns names'
    # In a mesh with no trunk, a tree drawn by its crown shader alone stands on its own lowest vertex.
    assert [p['foot'] for p in pieces(crown)] == [(1.5, 0.1, 2.5)]


def test_a_trunk_across_a_seam_is_judged_by_its_foot():
    # Two triangles of one trunk on either side of a seam at x = 1: drop is told the same foot for both (gf2glb.piece_feet), so one model
    # draws it whole.
    tris = [(TRUNK, 'FieldObjectShader', (0, 1, 2)), (TRUNK, 'FieldObjectShader', (1, 3, 2))]
    pos = [(0.8, 0.0, 0.0), (1.2, 0.0, 0.0), (0.8, 5.0, 0.0), (1.2, 5.0, 0.0)]
    feet = scenery_kinds.piece_feet(scenery_kinds.standing_pieces(tris, lambda v: pos[v]))
    assert feet == {0: 0, 1: 0, 2: 0, 3: 0}


M1 = [[0.01, 0, 0, 3.0], [0, 0.01, 0, 0.0], [0, 0, 0.01, 4.0], [0, 0, 0, 1]]


def test_on_the_grid_the_foot_is_the_grids_height_to_the_last_bit():
    ground = lambda x, z: 0.5 * x                                       # a grid that rises along x
    on = ('tree', 'on', (2.0, 0.01 * standing_glb.f32(1.0 / 0.01), 3.0), M1)        # as the importer writes it (32-bit model units)
    up = ('tree', 'up', (4.0, 2.5, 1.0), M1)
    by_a_bit = ('hedge', 'by a bit', (6.0, 0.01 * standing_glb.f32(3.0 / 0.01) + 1e-9, 1.0), M1)
    placed = [[1.0, 0, 0, 1.5], [0, 1.0, 0, 0.75], [0, 0, 1.0, 5.0], [0, 0, 0, 1]]     # a fill's thing at a height of its own: on it at 0
    fill = ('boulder', 'fill', (1.5, 0.75, 5.0), placed)
    got = float_census.on_the_grid([on, up, by_a_bit, fill], ground)
    assert [n for _, n, _, _ in got] == ['up', 'by a bit'], got
    assert round(got[0][3], 6) == 0.5


def quad(x0, z0, x1, z1, y):
    """Two ground triangles over a rectangle at height y."""
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def test_on_the_models_ground_a_foot_above_the_highest_ground_floats_and_one_in_it_stands():
    # Pallet's case: a lawn at 0.0 with a bank at 0.5; the grid says 0.0 there, the scene draws both.
    ground = float_census.SceneGround(quad(0, 0, 8, 8, 0.0) + quad(2, 2, 4, 4, 0.5), grid=lambda x, z: 0.0)
    good = ('tree', 'on the bank', (3.0, 0.5, 3.0), M1)
    sunk = ('tree', 'sunk as Let\'s Go has it', (5.0, -0.1, 5.0), M1)
    bad = ('tree', 'in the air', (6.0, 0.7, 6.0), M1)
    got = float_census.above_ground([good, sunk, bad], ground.at)
    assert [(n, round(g, 3)) for _, n, _, g in got] == [('in the air', 0.7)], got
    # Past the scene's ground the height grid is read.
    assert float_census.above_ground([('tree', 'far', (20.0, 0.0, 20.0), M1)], ground.at) == []


def test_only_the_feet_on_the_map_are_read():
    ps = [('tree', 'a', (1.0, 0.0, 1.0), M1), ('tree', 'b', (30.0, 0.0, 1.0), M1), ('tree', 'c', (-0.5, 0.0, 19.4), M1)]
    assert [p[1] for p in float_census.inside(ps, 24, 20)] == ['a', 'c'], 'b is past the map (24 wide)'


def test_the_importer_sets_each_foot_on_the_ground_and_the_crown_moves_with_its_trunk():
    # One mesh as gf2glb reads it: two trunks (each split at a seam into two parts that share a place), two crown cards, a shadow.
    mats = [dict(name=TRUNK, shader='FieldObjectShader'), dict(name=CROWN, shader='FieldTreeShader05'),
            dict(name='area02_tree2_shadow1', shader='FieldShadowOnlyShader')]
    pos = [(0.0, 10.0, 0.0), (1.0, 10.0, 0.0), (0.0, 50.0, 0.0),             # trunk A, part 1 (foot at y 10, x 0)
           (1.0, 10.0, 0.0), (1.0, 50.0, 0.0), (0.0, 50.0, 0.0),             # trunk A, part 2 (shares two places with part 1)
           (100.0, 30.0, 0.0), (101.0, 30.0, 0.0), (100.0, 70.0, 0.0),       # trunk B
           (-20.0, 5.0, 0.0), (20.0, 5.0, 0.0), (0.0, 90.0, 0.0),            # crown card over A, hanging below A's foot
           (90.0, 40.0, 0.0), (110.0, 40.0, 0.0), (100.0, 95.0, 0.0),        # crown card over B
           (-30.0, 0.0, 0.0), (30.0, 0.0, 0.0), (0.0, 0.0, 30.0)]            # A's shadow (not drawn)
    mesh = dict(polys=[dict(material=0, faces=[0, 1, 2, 3, 4, 5, 6, 7, 8]), dict(material=1, faces=[9, 10, 11, 12, 13, 14]),
                       dict(material=2, faces=[15, 16, 17])])
    m = dict(materials=mats)
    comps = gf2glb.components(len(pos), [p['faces'] for p in mesh['polys']])
    stand = lambda x, z: 0.25 * x + 7.0                  # the ground the game draws (model units)
    tris = gf2glb.standing_tris(m, mesh, lambda pi, t: True)
    assert all(t[0] != 'area02_tree2_shadow1' for t in tris), 'the shadow is not drawn'
    crowns = {9: 0, 10: 0, 11: 0, 12: 6, 13: 6, 14: 6}                     # each card's trunk (tree_crowns.owners)
    dy, exact, clash = scenery_kinds.standing_seats(scenery_kinds.standing_pieces([t[:3] for t in tris], lambda v: pos[v], crowns), pos, comps,
                                                    stand)
    owner = {v: ci for ci, comp in enumerate(comps) for v in comp}
    assert exact[0] == 7.0 and exact[1] == 7.0 and exact[3] == 7.0, 'trunk A\'s lowest vertices on the ground at its foot (x 0)'
    assert dy[owner[0]] == dy[owner[3]] == -3.0, 'both parts of trunk A move as one'
    assert dy[owner[6]] == 25.0 + 7.0 - 30.0 and exact[6] == 32.0
    assert dy[owner[9]] == dy[owner[0]] and dy[owner[12]] == dy[owner[6]], 'each crown card moves with its own trunk'
    assert owner[15] not in dy and not clash


def thing_glb(path):
    """A fill's thing as gf2glb makes it: a root at scale 0.01 holding one mesh of two trunks, each with its foot at height 0."""
    pos = [(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (0.0, 80.0, 0.0),           # trunk A
           (200.0, 0.0, 0.0), (210.0, 0.0, 0.0), (200.0, 80.0, 0.0)]      # trunk B, two tiles east
    pb = b''.join(struct.pack('<3f', *p) for p in pos)
    ib = struct.pack('<6I', 0, 1, 2, 3, 4, 5)
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])],
             nodes=[dict(name='letsgo_root', translation=[-1.0, 0.0, 0.0], scale=[0.01, 0.01, 0.01], children=[1]), dict(name='g', mesh=0)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])],
             materials=[dict(name=TRUNK + '|stem01_com', extras=dict(lg=dict(shader='FieldObjectShader')))],
             accessors=[dict(bufferView=0, componentType=5126, count=6, type='VEC3', min=[0, 0, 0], max=[210, 80, 0]),
                        dict(bufferView=1, componentType=5125, count=6, type='SCALAR')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=len(ib))],
             buffers=[dict(byteLength=len(pb) + len(ib))])
    g = standing_glb.Glb.__new__(standing_glb.Glb)
    g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {}
    g.save(path)


def test_a_fills_pieces_each_stand_on_the_ground_under_their_own_foot():
    d = tempfile.mkdtemp()
    thing = os.path.join(d, 'thing.glb')
    thing_glb(thing)
    flat = lambda x, z: 0.4
    # Flat ground: the thing itself, placed at the ground's height.
    assert standing_glb.seat_fill(thing, (5.0, 7.0, 0.8), flat, os.path.join(d, 'a.glb')) == (thing, 0.4)
    # Ground rising along x: the second tree is moved in a copy, and the census reads both feet on the grid.
    rising = lambda x, z: 0.1 + 0.3 * x
    path, y = standing_glb.seat_fill(thing, (5.0, 7.0, 0.8), rising, os.path.join(d, 'b.glb'))
    assert path != thing and os.path.exists(path)
    g = standing_glb.Glb(path)
    g.j['nodes'].append(dict(name='fill', translation=[5.0, y, 7.0], scale=[0.8, 0.8, 0.8], children=[0]))
    feet = []
    for nodes, names, m in g.mesh_nodes(tops=[len(g.j['nodes']) - 1]):
        got, places, _ = g.pieces(nodes[-1], m)
        feet += [('tree', 'n', places[p['foot']], m) for p in got if p['foot'] is not None]
    assert len(feet) == 2 and feet[0][2][1] != feet[1][2][1]
    assert float_census.on_the_grid(feet, rising) == [], 'both feet on the grid to the last bit'
    assert json.loads(json.dumps(y)) == y


def test_where_the_grid_changes_under_a_placed_fill_only_its_own_pieces_move_and_only_in_that_placement():
    # BUG-d0c5aab6: standing_glb.seat_again, after the wet rules' W1 raised samples under fills seated before it. One thing placed on three
    # cells is one mesh the three placements share; the middle one's second tree stands where the ground rose.
    import glb_merge
    d = tempfile.mkdtemp()
    thing = os.path.join(d, 'thing.glb')
    thing_glb(thing)
    flat = lambda x, z: 0.4
    points = []
    for z in (7.0, 10.0, 13.0):
        path, y = standing_glb.seat_fill(thing, (5.0, z, 0.8), flat, os.path.join(d, 'c.glb'))
        assert path == thing
        points.append((5.0, y, z, 0.8))
    fills = os.path.join(d, 'fills.glb')
    glb_merge.merge([(thing, points)], fills)
    raised = lambda x, z: 0.4 + (0.25 if abs(z - 10.0) < 0.5 and x > 5.0 else 0.0)
    feet = lambda: float_census.read_scene(fills)[0]
    assert len(float_census.on_the_grid(feet(), raised)) == 1, 'as placed, the middle placement\'s second tree is off the raised grid'
    before = standing_glb.Glb(fills)
    shared = [n['mesh'] for n in before.j['nodes'] if 'mesh' in n]
    assert len(shared) == 3 and len(set(shared)) == 1
    assert standing_glb.seat_again(fills, flat, raised) == 1
    assert float_census.on_the_grid(feet(), raised) == [], 'every foot on the grid as it is now, to the last bit'
    g = standing_glb.Glb(fills)
    meshes = [n['mesh'] for n in g.j['nodes'] if 'mesh' in n]
    assert meshes[0] == meshes[2] == shared[0] and meshes[1] != shared[0], 'the middle placement draws a copy of its own'
    ai = before.j['meshes'][shared[0]]['primitives'][0]['attributes']['POSITION']
    assert g.read(ai) == before.read(ai), 'the other placements keep the mesh as it was, bit for bit'
    assert standing_glb.seat_again(fills, flat, raised) == 0, 'run again: nothing to move'


def ground_glb(path, faces):
    """A scene of ground: `faces` [(material, [three (x, y, z) corners])]."""
    g = gf2glb.GLB()
    by = {}
    for mat, tri in faces:
        by.setdefault(mat, []).append(tri)
    prims = []
    for mat, tris in by.items():
        mi = g.material(mat, None, False, True, color=(0.4, 0.6, 0.3, 1.0), extras=dict(kind=0, shader='FieldGroundShader', tex=[], cloud=-1))
        pos = [v for tri in tris for v in tri]
        prims.append(dict(attributes=dict(POSITION=g.acc(pos, 'VEC3', minmax=True)), indices=g.acc(list(range(len(pos))), 'SCALAR', comp=5125, target=34963),
                          material=mi, mode=4))
    g.j['meshes'].append(dict(primitives=prims))
    g.j['nodes'].append(dict(name='ground', mesh=0))
    g.j['scenes'][0]['nodes'].append(0)
    g.save(path)
    return path


def test_the_ground_a_fill_stands_on_is_the_drawn_ground_that_faces_up_nearest_the_grid_or_the_grid_where_the_game_draws_its_own():
    # BUG-b38add71: on a map that keeps its own ground the game draws the model's ground, not the grid; 0.20.5's Pewter City stood its west
    # edge's fill trees on the grid, 2.5 tiles over the lawn the model draws at a cliff's foot (the levelling raised the grid there).
    import terrain
    d = tempfile.mkdtemp()
    lawn = [('grass01_com', [(0.0, 6.84, 0.0), (4.0, 6.84, 4.0), (4.0, 6.84, 0.0)]), ('grass01_com', [(0.0, 6.84, 0.0), (0.0, 6.84, 4.0), (4.0, 6.84, 4.0)])]
    face = [('cliff01_01_area03_rock01_02_area03', [(0.0, 6.84, 1.0), (0.0, 10.3, 1.0), (4.0, 10.3, 1.4)])]        # a cliff's face: drawn, no place to stand
    mound = [('grass01_com', [(2.0, 7.34, 2.0), (3.0, 7.34, 3.0), (3.0, 7.34, 2.0)])]
    up = terrain.up_ground([ground_glb(os.path.join(d, 'g.glb'), lawn + face + mound)])
    assert len(up) == 3, 'the face is left out'
    lawn_y, mound_y = standing_glb.f32(6.84), standing_glb.f32(7.34)      # as the file holds them
    grid = [[9.37] * 4 for _ in range(4)]
    at = terrain.DrawnGround(up, 1, grid).at
    assert at(1.0, 2.0) == lawn_y, 'the lawn under a grid the levelling raised'
    assert at(2.9, 2.2) == mound_y, 'where the lawn and a mound are drawn: the one nearer the grid'
    low = [[6.9] * 4 for _ in range(4)]
    assert terrain.DrawnGround(up, 1, low).at(2.9, 2.2) == lawn_y, 'the mound is not the ground the lower grid stands for'
    holes = ['0000', '0000', '0000', '0001']
    assert terrain.DrawnGround(up, 1, grid, holes).at(1.6, 2.0) == 9.37, 'beside a hole the game draws the grid: a fill stands on it'
    wet = lambda cx, cz: (cx, cz) == (2, 2)
    assert terrain.DrawnGround(up, 1, grid, holes, wet).at(1.6, 2.0) == lawn_y, 'never on a FireRed water cell'
    assert terrain.DrawnGround(up, 1, grid).at(6.0, 6.0) == 9.37, 'nothing drawn: the grid'


def test_a_branch_drawn_on_a_trunk_is_not_a_piece_off_the_ground():
    # Viridian's tree07 (viridian_5.glb, mesh node 119, cell (20, 36)): the model draws a tree as a trunk piece standing on the ground plus small
    # branch pieces (5 vertices) that share no vertex and no place with it, so standing_pieces gives each its own foot, 1.2 tiles up the trunk.
    # They are the trunk's own branches, not trees in the air: the census reads a piece that lies inside another piece's span as that piece's.
    trunk = {'foot': 'a', 'verts': {'a', 'b', 'c'}}
    branch = {'foot': 'd', 'verts': {'d', 'e'}}
    far = {'foot': 'g', 'verts': {'g', 'h'}}                   # a piece beside the trunk, not touching it: a tree of its own
    place = {'a': (0.0, 0.0, 0.0), 'b': (1.0, 0.0, 0.0), 'c': (0.5, 3.0, 0.5), 'd': (0.2, 1.5, 0.1), 'e': (0.8, 2.0, 0.4),
             'g': (5.0, 1.5, 0.0), 'h': (5.5, 2.0, 0.0)}
    assert float_census.own_pieces([trunk, branch, far], place.__getitem__) == [trunk, far]
    # a piece that stands lower than the trunk's foot, or beside it at the same height, is not a branch of it
    low = {'foot': 'x', 'verts': {'x', 'y'}}
    place.update(x=(0.3, -1.0, 0.1), y=(0.6, -0.5, 0.2))
    assert float_census.own_pieces([trunk, low], place.__getitem__) == [trunk, low]
