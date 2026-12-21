"""Card groves: a tree mesh with no trunk (nothing says which cards are one tree). The importer keeps each card's authored height over the model's
own ground on FireRed's ground (scenery_kinds.standing_seats), and the census judges the grove of a mesh node as ONE piece (float_census.grove).
The real-model checks need your own Let's Go files (FIRERED_LETSGO_ROMFS: route2's models) and, for the census, the folder of a made import
(FIRERED_CENSUS_ASSETS: the folder that holds letsgo/scenery.json, with celadon and route13 in it); they are skipped without them.
"""
import json
import os
import sys
import tempfile

import numpy as np
import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import float_census  # noqa: E402
import gf2glb  # noqa: E402
import scenery_kinds  # noqa: E402
import standing_glb  # noqa: E402

CARD, CARD_SHADER = 'tree007', 'FieldTreeShader05'
TRUNK, TRUNK_SHADER = 'area02_tree2_tree_miki', 'FieldObjectShader'
ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
ASSETS = os.environ.get('FIRERED_CENSUS_ASSETS')
needs_romfs = pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS or ''), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
needs_assets = pytest.mark.skipif(not ASSETS or not os.path.isdir(ASSETS or ''), reason='FIRERED_CENSUS_ASSETS is not set: needs a made import')


def f32(v):
    return float(np.float32(v))


def card(x, y, h=0.5):
    """One card standing at x, its corners at heights y and y + h."""
    return [(x, y, 0.0), (x + 0.4, y, 0.0), (x, y + h, 0.0), (x + 0.4, y + h, 0.0)]


def grove():
    """Three cards of one grove (the lowest at x 0, a higher one over it at x 0.125, one far off at x 9) as vertex places and triangles."""
    pos = card(0.0, 0.5) + card(0.125, 0.875) + card(9.0, 0.7)
    tris = [(CARD, CARD_SHADER, (4 * c, 4 * c + 1, 4 * c + 2)) for c in range(3)] + [(CARD, CARD_SHADER, (4 * c + 1, 4 * c + 3, 4 * c + 2)) for c in range(3)]
    return pos, tris


def test_the_pieces_of_a_mesh_with_no_trunk_are_cards_and_those_of_a_mesh_with_a_trunk_are_not():
    pos, tris = grove()
    got = scenery_kinds.standing_pieces(tris, lambda v: pos[v], {})
    assert [p['card'] for p in got] == [True, True, True]
    trunk = [(TRUNK, TRUNK_SHADER, (12, 13, 14))]
    pos2 = pos + [(2.0, 0.3, 3.0), (2.2, 0.3, 3.0), (2.0, 2.0, 3.0)]
    owner = {v: 12 for t in tris for v in t[2]}
    kept = scenery_kinds.standing_pieces(tris + trunk, lambda v: pos2[v], owner)
    assert [p['card'] for p in kept] == [False, False, False, False]


def seats(authored, stand=lambda x, z: 10.0 + x):
    pos, tris = grove()
    pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], {})
    comps = gf2glb.components(len(pos), [t[2] for t in tris])
    return pos, comps, scenery_kinds.standing_seats(pieces, pos, comps, stand, authored)


def test_a_card_keeps_its_authored_height_over_the_ground_and_no_card_is_set_on_its_foot():
    ground = {0.0: 0.5, 0.125: 0.5, 9.0: 0.25}
    pos, comps, (dy, exact, clash) = seats(lambda x, z: ground[x])
    part = {v: ci for ci, comp in enumerate(comps) for v in comp}
    # stand(x) = 10 + x: the card at x 0 moves by 10 - 0.5, the one over it (foot y 0.875) by 10.125 - 0.5, the far one by 19 - 0.25.
    assert dy[part[0]] == 10.0 - 0.5 and dy[part[4]] == 10.125 - 0.5 and dy[part[8]] == 19.0 - 0.25
    assert pos[4][1] + dy[part[4]] - 10.125 == pos[4][1] - 0.5, 'the card over the first keeps its height over the ground'
    assert exact == {} and not clash, 'no vertex of a card is set to the ground'


def test_a_card_with_no_authored_ground_under_it_stops_by_name():
    with pytest.raises(scenery_kinds.CardNoGround, match=r'CardNoGround: a card of a mesh with no trunk has no authored ground under its lowest vertex at model place \(0\.000, 0\.000\)'):
        seats(lambda x, z: None)
    with pytest.raises(scenery_kinds.CardNoGround, match='no authored ground given'):
        seats(None)


def cut_tree():
    """One small tree drawn as two cards that only a third triangle joins (the part is one), at x 0 (foot y 0.5) and x 3 (foot y 0.2, the lower).
    The low-crown cut (SF-15) takes that third triangle: the drawn list holds the two cards alone, so the tree is two pieces in one part."""
    pos = [(0.0, 0.5, 0.0), (0.4, 0.5, 0.0), (0.0, 1.0, 0.0), (3.0, 0.2, 0.0), (3.4, 0.2, 0.0), (3.0, 0.7, 0.0), (1.5, 1.5, 0.0)]
    a, b, joint = (CARD, CARD_SHADER, (0, 1, 2)), (CARD, CARD_SHADER, (3, 4, 5)), (CARD, CARD_SHADER, (2, 5, 6))
    return pos, [a, b, joint], [a, b]


def test_a_cut_card_tree_of_one_part_is_not_a_clash_and_the_part_takes_the_lowest_cards_seat():
    pos, whole, drawn = cut_tree()
    comps = gf2glb.components(len(pos), [t[2] for t in whole])
    assert len([c for c in comps if len(c) > 1]) == 1, 'the joining triangle makes the tree one part'
    pieces = scenery_kinds.standing_pieces(drawn, lambda v: pos[v], {})
    assert len(pieces) == 2 and all(p['card'] for p in pieces), 'with that triangle cut the tree is two pieces'
    stand, authored = (lambda x, z: 10.0 + x), (lambda x, z: 0.5)
    dy, exact, clash = scenery_kinds.standing_seats(pieces, pos, comps, stand, authored)
    part = {v: ci for ci, comp in enumerate(comps) for v in comp}
    assert not clash, 'two fragments of one cut card tree are one tree: no clash'
    assert dy[part[0]] == dy[part[3]] == 13.0 - 0.5, "the part moves together, by the seat of its lowest card (foot y 0.2, at x 3)"
    assert exact == {}
    scenery_kinds.refuse_clash(clash, 'route2')


def test_the_fragments_joined_in_one_part_are_counted_and_named_in_one_line_per_group():
    pos, whole, drawn = cut_tree()
    comps = gf2glb.components(len(pos), [t[2] for t in whole])
    stand, authored = (lambda x, z: 10.0 + x), (lambda x, z: 0.5)
    for tris, joined in ((drawn, 1), (whole, 0)):
        pieces = scenery_kinds.standing_pieces(tris, lambda v: pos[v], {})
        scenery_kinds.FOLDED[0] = 0
        scenery_kinds.standing_seats(pieces, pos, comps, stand, authored)
        assert scenery_kinds.FOLDED[0] == joined, 'one fragment joined when the joining triangle is cut, none when the tree is whole'
    assert gf2glb.fold_line('route2_5.glb', 58, 1) == 'route2_5.glb, group 58: C39c: 1 card fragment(s) of one part take one seat'


def test_the_census_judges_the_grove_of_a_node_as_one_piece_on_its_lowest_vertex():
    pos, tris = grove()
    got = scenery_kinds.standing_pieces(tris, lambda v: pos[v], {})
    m = (None, 1.0, None, 0.0)
    one = float_census.grove(got, dict(enumerate(pos)), 'node#7', m)
    assert one == ('tree', 'node#7 [card grove, 3 cards]', (0.0, 0.5, 0.0), m)
    assert float_census.grove([p for p in got if not p['card']], dict(enumerate(pos)), 'node#7', m) is None


def test_the_model_ground_under_a_point_is_none_where_a_sample_of_its_read_is_a_hole():
    import import_letsgo_field as imp
    grid = [[1.0, 1.0, 2.0, 2.0], [1.0, 1.0, 2.0, 2.0]]
    holes = [[False, False, True, False], [False, False, False, False]]
    res = 4      # sample i is the tile span [(i - 0.5) / 4 - 0.5, (i + 0.5) / 4 - 0.5)
    assert imp.authored_ground(res, grid, holes, -0.4, -0.4) == 1.0
    assert imp.authored_ground(res, grid, holes, 0.1, -0.4) is None, 'sample 2 of row 0 is a hole'
    assert imp.authored_ground(res, grid, holes, 5.0, -0.4) == 2.0, 'past the edge: read at the edge sample, as the game clamps it'
    # between samples 1 and 2 of row 0 the read blends the hole's copied height: no ground there either
    assert imp.authored_ground(res, grid, holes, -0.05, -0.4) is None, 'sample 2 of row 0 has weight in the blend'


# --- On the real models (your own Let's Go files) ---

def route2(area, name):
    import import_letsgo_field as imp
    work = tempfile.mkdtemp()
    rows = [r for r in imp.plan()['route2'] if r['model'] == name]
    r = rows[0]
    root = (r['root'][0], r['root'][1], imp.SCALE)
    rec = imp.Models(ROMFS, work).get(area, name, root)
    fm = imp.world()['route2']
    res, grid, holes = imp.terrain.heightmap(rec['m'], root, len(fm['tiles'][0]), len(fm['tiles']), holes=True)
    return imp, rec, root, work, res, grid, holes


@needs_romfs
@pytest.mark.parametrize('area,name', [('area02', 'road002_1_00'), ('area03', 'road002_2_00')])
def test_the_real_route2_cards_keep_their_authored_height_over_the_ground_exactly(area, name):
    imp, rec, root, work, res, grid, holes = route2(area, name)
    tx, tz, s = root

    def authored(x, z):
        a = imp.authored_ground(res, grid, holes, x * s + tx, z * s + tz)
        return None if a is None else a / s
    # A ground of FireRed's that is not the model's (rising along z from 0.25 tile), so every card has to move.
    stand = lambda x, z: 25.0 + 0.01 * z
    before, after = os.path.join(work, 'before.glb'), os.path.join(work, 'after.glb')
    gf2glb.convert(rec['tmp'], rec['texdir'], before, root=root, lift=lambda x, z: 0.0)
    gf2glb.convert(rec['tmp'], rec['texdir'], after, root=root, lift=lambda x, z: 0.0, stand=stand, authored=authored)
    a, b = standing_glb.Glb(before), standing_glb.Glb(after)
    positions = lambda g: {pr['attributes']['POSITION'] for mj in g.j['meshes'] for pr in mj['primitives']}
    before_y, after_y = ({ai: [v[1] for v in g.read(ai)] for ai in positions(g)} for g in (a, b))
    seen = 0
    for nodes, _, m in b.mesh_nodes():      # the pieces as the made file reads them
        got, _, _ = b.pieces(nodes[-1], m)
        if not any(p['card'] for p in got):
            continue
        for p in (p for p in got if p['card']):
            ai, vi = p['foot']
            x, z = b.read(ai)[vi][0], b.read(ai)[vi][2]
            dy = stand(f32(x), f32(z)) - authored(f32(x), f32(z))
            for (aj, vj) in p['verts']:
                assert after_y[aj][vj] == f32(before_y[aj][vj] + dy), 'every vertex of a card moves by stand less the authored ground at its lowest vertex'
            seen += 1
    assert seen > 0, 'the model has trunkless card meshes (road002_1_00 meshes 57 and 58, road002_2_00 meshes 32 and 33)'



@needs_romfs
def test_a_seat_that_applies_nowhere_writes_the_file_byte_for_byte_and_one_that_applies_moves_only_its_own_parts():
    # C39b (BUG-85342e11): on a map that keeps its own ground, only a part a seat moves is written from the 32-bit places; every other vertex keeps
    # the place it has without the seat, so the confirming import changes only the maps whose pieces move.
    imp, rec, root, work, res, grid, holes = route2('area02', 'road002_1_00')
    tx, tz, s = root
    lift = lambda x, z: 0.0137 * x - 0.021 * z + 0.3      # every part moves by the change under its middle, a standing piece whole (Q1)
    plain, none, some = (os.path.join(work, n) for n in ('plain.glb', 'none.glb', 'some.glb'))
    # Without a seat: the pieces read, as the importer's area scene reads them (its drop), and nothing dropped.
    gf2glb.convert(rec['tmp'], rec['texdir'], plain, root=root, lift=lift, drop=lambda name, info: False)
    gf2glb.convert(rec['tmp'], rec['texdir'], none, root=root, lift=lift, stand=lambda x, z: None, seat_moves_only=True)
    assert open(plain, 'rb').read() == open(none, 'rb').read(), 'a seat that applies nowhere changes no byte'
    west = lambda x, z: 30.0 if x * s + tx < 8.0 else None      # the feet west of x 8 stand on a ground of 30 (model units)
    gf2glb.convert(rec['tmp'], rec['texdir'], some, root=root, lift=lift, stand=west, seat_moves_only=True)
    a, b = standing_glb.Glb(plain), standing_glb.Glb(some)
    moved = kept = 0
    for (nodes, _, m), (_, _, mb) in zip(a.mesh_nodes(), b.mesh_nodes()):
        got, places, _ = b.pieces(nodes[-1], mb)
        for p in got:
            if p['foot'] is None:
                continue
            x = places[p['foot']][0]
            for ai, vi in p['verts']:
                if x < 8.0:
                    continue
                assert b.read(ai)[vi] == a.read(ai)[vi], 'a piece no seat moves keeps its place exactly'
                kept += 1
            if x < 8.0:
                ai, vi = p['foot']
                assert abs(b.read(ai)[vi][1] - 30.0) < 1e-4 or p['card'], 'a seated foot stands on the ground the seat gives (model units, as the file holds it)'
                moved += 1
    assert moved and kept


# --- The census of made files ---

@needs_assets
def test_the_route13_groves_float_by_the_gaps_lets_go_authored_them_and_celadons_does_not():
    import terrain
    got = {}
    for mid, scene in (('celadon', 'celadon_12.glb'), ('route13', 'route13_0.glb')):
        hj = json.load(open(os.path.join(ASSETS, 'letsgo', mid + '_height.json'), encoding='utf-8'))
        grid = lambda x, z, hj=hj: terrain.sample(hj['res'], hj['grid'], x, z)
        _, ground, groves = float_census.read_scene(os.path.join(ASSETS, 'letsgo', scene))
        got[mid] = {g[1]: gap for g in float_census.above_ground(float_census.inside(groves, hj['width'], hj['height']), float_census.SceneGround(ground, grid).at)
                    for gap in [g[3]]}
        got[mid + '/groves'] = [g[1] for g in groves]
    assert sum(n.endswith('#132 [card grove, 1169 cards]') for n in got['celadon/groves']) == 1, 'celadon_12 node 132 is one grove of 1169 cards'
    assert not any('#132 ' in n for n in got['celadon']), 'celadon_12 node 132: 0 floating'
    assert {n.split(' ')[0][-3:]: gap for n, gap in got['route13'].items()} == {'#45': 0.021247808283034797, '#46': 0.031689416198730225}
    assert len(got['route13/groves']) == 2


# --- A fill's thing ---

def card_thing_glb(path):
    """A fill's thing as gf2glb makes it for two trunkless cards, two tiles apart: the first stands on the thing's lowest ground (file height 0, its
    lowest vertex), the second 30 model units over it (file height 30)."""
    import struct
    pos = [(0.0, 0.0, 0.0), (40.0, 0.0, 0.0), (0.0, 50.0, 0.0),
           (200.0, 30.0, 0.0), (240.0, 30.0, 0.0), (200.0, 80.0, 0.0)]
    pb = b''.join(struct.pack('<3f', *p) for p in pos)
    ib = struct.pack('<6I', 0, 1, 2, 3, 4, 5)
    name = CARD + '|c'
    j = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])],
             nodes=[dict(name='letsgo_root', translation=[-1.0, 0.0, 0.0], scale=[0.01, 0.01, 0.01], children=[1]), dict(name='g', mesh=0)],
             meshes=[dict(primitives=[dict(attributes=dict(POSITION=0), indices=1, material=0)])],
             materials=[dict(name=name, extras=dict(lg=dict(shader=CARD_SHADER)))],
             accessors=[dict(bufferView=0, componentType=5126, count=6, type='VEC3', min=[0, 0, 0], max=[240, 80, 0]),
                        dict(bufferView=1, componentType=5125, count=6, type='SCALAR')],
             bufferViews=[dict(buffer=0, byteOffset=0, byteLength=len(pb)), dict(buffer=0, byteOffset=len(pb), byteLength=len(ib))],
             buffers=[dict(byteLength=len(pb) + len(ib))])
    g = standing_glb.Glb.__new__(standing_glb.Glb)
    g.j, g.bin, g.shader_of = j, bytearray(pb + ib), {name: CARD_SHADER}
    g.save(path)


def test_a_fills_cards_move_by_the_ground_change_at_their_foot_and_are_not_set_on_it():
    d = tempfile.mkdtemp()
    thing = os.path.join(d, 'thing.glb')
    card_thing_glb(thing)
    rising = lambda x, z: 0.1 + 0.3 * x
    path, first = standing_glb.seat_fill(thing, (5.0, 7.0, 0.8), rising, os.path.join(d, 'b.glb'))
    assert path != thing
    before, g = standing_glb.Glb(thing).read(0), standing_glb.Glb(path)
    g.j['nodes'].append(dict(name='fill', translation=[5.0, first, 7.0], scale=[0.8, 0.8, 0.8], children=[0]))
    after = g.read(0)
    seen = 0
    for nodes, _, m in g.mesh_nodes(tops=[len(g.j['nodes']) - 1]):
        got, places, _ = g.pieces(nodes[-1], m)
        assert [p['card'] for p in got] == [True, True]
        for p in got:
            ai, vi = p['foot']
            fx, _, fz = places[p['foot']]
            want = f32((rising(fx, fz) - m[1][3]) / m[1][1])
            assert [after[v][1] for (_, v) in sorted(p['verts'])] == [f32(before[v][1] + want) for (_, v) in sorted(p['verts'])], \
                'each card moves, whole, by the ground change at its foot against the placement'
            seen += want != 0.0
    assert seen == 1, 'the first card is the placement itself (no move), the second is moved by the rising ground'


@needs_romfs
def test_a_convert_with_a_cut_a_stand_and_a_drop_that_reads_the_foot_asks_no_standing_triangle_and_tells_drop_what_it_tells_everywhere():
    imp, rec, root, work, res, grid, holes = route2('area02', 'road002_1_00')
    tx, tz, s = root
    asked, told = [], []

    def drop(name, info):
        told.append(len(info))
        return info[4] is not None and False      # reads the foot slot: a 4-item tuple would stop here with an IndexError
    cut = lambda name, corners: asked.append(name)      # cuts nothing (None), notes what it was asked
    authored = lambda x, z: (lambda a: None if a is None else a / s)(imp.authored_ground(res, grid, holes, x * s + tx, z * s + tz))
    gf2glb.convert(rec['tmp'], rec['texdir'], os.path.join(work, 'cut.glb'), root=root, lift=lambda x, z: 0.0, stand=lambda x, z: 25.0 + 0.01 * z,
                   authored=authored, drop=drop, cut=cut)
    assert asked and all(scenery_kinds.standing_piece(n) is None for n in asked), 'a face of a tree, hedge or boulder is never asked to be cut'
    assert set(told) == {5}, 'drop is told (x, z, top y, corners, foot) for every face, the cut\'s too'
