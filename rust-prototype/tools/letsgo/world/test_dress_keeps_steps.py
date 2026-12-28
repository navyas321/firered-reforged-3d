"""Brilliant Diamond's dress takes the place of the first dress's FLOOR alone: it took every row marked `dress` but the walls, and with them
the steps of every flight and the edges of a mass (BUG-5e1a7bf0, Mt. Ember and Navel Rock)."""
import json

import make_zone
import sinnoh_dress

CUTS = {part: ('pieces/%s.glb' % part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}
ZONE = dict(kind='route', cells=['#.#', '#.#', '#.#', '#.#'], floor=[' g ', ' x ', ' x ', ' g '], floor_kinds={'x': 'stairs', 'g': 'grass'},
            walls=['r r'] * 4, heights=[[200] * 3, [200] * 3, [100] * 3, [100] * 3])


def test_a_dressed_summit_keeps_its_steps_and_edges_and_loses_the_floor_s_rows(tmp_path):
    steps = make_zone.stair_pieces(ZONE, CUTS)
    edge = dict(model='pieces/edge.glb', at=[0.5, 0, 0.5], turn=0, scale=[1, 1, 1], dress=True)
    floor = dict(model='pieces/floor.glb', at=[1.5, 0, 1.5], turn=0, scale=[1, 1, 1], dress='floor')
    listed = tmp_path / 'models' / 'summit.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[floor, edge, *steps])), encoding='utf-8')
    sinnoh_dress.undressed(str(tmp_path), 'summit', shell=False)
    assert steps and json.loads(listed.read_text(encoding='utf-8'))['pieces'] == [edge, *steps]


def test_the_made_ground_says_which_of_its_pieces_is_floor(tmp_path, monkeypatch):
    worn = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): worn.append(sorted(shapes)))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece', dress=True), set()))
    zone = dict(kind='route', cells=['#..'], walls=['r  '])
    pieces, _ = make_zone.ground_of_place(str(tmp_path), zone, {'ground': [(('donor',), dict(ground=1, wall=2, lid=2))]})
    assert sorted(zip([p['dress'] for p in pieces], worn)) == [('floor', ['grass']), ('wall', ['lid', 'wall'])]


def test_a_floor_tile_of_the_first_dress_says_it_is_floor():
    rows = make_zone.dressed(dict(zone='c', kind='room', cells=['..']), dict(floor=dict(ground='pieces/tile.glb')))
    assert rows and {r['dress'] for r in rows} == {'floor'}


def test_the_lawn_under_a_grass_cell_s_tufts_stays(tmp_path, monkeypatch):
    """A kind with a lawn of its own (Mt. Ember's mountain) lays it under its grass cells; the second dress's floor took it, and the tufts
    stood on stone."""
    worn = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): worn.append(sorted(shapes)))
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='piece', dress=True), set()))
    zone = dict(kind='route', cells=['#..'], walls=['r  '])
    pieces, _ = make_zone.ground_of_place(str(tmp_path), zone, {'lawn': True, 'ground': [(('donor',), dict(ground=1, wall=2, lid=2))]})
    assert sorted(zip([str(p['dress']) for p in pieces], worn)) == [('True', ['grass']), ('wall', ['lid', 'wall'])]


def test_the_second_dress_lays_no_floor_over_that_lawn(monkeypatch):
    seen = []
    monkeypatch.setattr(sinnoh_dress, 'props', lambda pieces, mesh_of: [])
    monkeypatch.setattr(sinnoh_dress, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(sinnoh_dress, 'stood', lambda surface, world: ([], None))
    monkeypatch.setattr(sinnoh_dress, 'pictured', lambda material: material)
    monkeypatch.setattr(sinnoh_dress, 'role_of', lambda name: 'floor')
    piece = dict(name='floor01', mesh=0, world=None, materials=[dict(name='m')])
    zone = dict(zone='mountain', kind='route', cells=['...'], floor=['ggf'], floor_kinds={'g': 'grass', 'f': 'ground'})
    for lawned in (True, False):
        monkeypatch.setattr(make_zone, 'lawned', lambda z, lawned=lawned: lawned, raising=False)
        drawn = sinnoh_dress.tiled(zone, [piece], lambda mesh: dict(triangles=[[(0, 1, 2)]]))
        seen.append(sorted({p[0] for _, positions, *_ in drawn for p in positions}))
    assert seen[0] == [2.0, 3.0] and seen[1] == [0.0, 1.0, 2.0, 3.0]


def test_what_a_layer_stands_on_a_dressed_place_is_all_still_there(tmp_path):
    """People, items, signs and doors stand in the made world's own file, which no dress writes; in the piece list only floor pieces and the walls a room of
    the dress's own replaces leave, so whatever stands on the furniture (a counter's ball, a lamp, a door's own leaf) stays."""
    world = tmp_path / 'made-world.json'
    world.write_text(json.dumps(dict(people=[1], items=[2], signs=[3], doors=[dict(id='d')])), encoding='utf-8')
    things = [dict(model='pieces/%s.glb' % n, at=[1.5, 1, 1.5], turn=0, scale=[1, 1, 1], **more)
              for n, more in (('counter', {}), ('ball', {}), ('lamp', dict(ours=True)), ('leaf', dict(door='d')))]
    floor = dict(model='pieces/floor.glb', at=[1.5, 0, 1.5], turn=0, scale=[1, 1, 1], dress='floor')
    listed = tmp_path / 'models' / 'hall.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[floor, *things])), encoding='utf-8')
    before = world.read_bytes()
    sinnoh_dress.undressed(str(tmp_path), 'hall')
    assert json.loads(listed.read_text(encoding='utf-8'))['pieces'] == things and world.read_bytes() == before


def test_the_second_dress_floors_every_shut_cell_the_first_dress_floored(tmp_path, monkeypatch):
    """Trainer Tower's post rows: shut cells on the room's outline that the first dress floored showed black under the posts."""
    monkeypatch.setattr(sinnoh_dress, 'props', lambda pieces, mesh_of: [])
    monkeypatch.setattr(sinnoh_dress, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(sinnoh_dress, 'stood', lambda surface, world: ([], None))
    monkeypatch.setattr(sinnoh_dress, 'pictured', lambda material: material)
    monkeypatch.setattr(sinnoh_dress, 'role_of', lambda name: 'floor')
    piece = dict(name='floor01', mesh=0, world=None, materials=[dict(name='m')])
    zone = dict(zone='hall', kind='room', cells=['##.', '##.'])
    listed = tmp_path / 'models' / 'hall.json'
    listed.parent.mkdir()
    rows = [dict(model='f', at=[x + 0.5, 0, z + 0.5], turn=0, scale=[1, 1, 1], dress='floor') for x, z in ((1, 0), (1, 1), (2, 0))]
    listed.write_text(json.dumps(dict(pieces=[*rows, dict(model='post', at=[0.5, 0, 0.5])])), encoding='utf-8')
    floored = sinnoh_dress.floored_by(str(tmp_path), 'hall')
    assert floored == {(1, 0), (1, 1), (2, 0)}

    def cells_floored(taken):
        drawn = sinnoh_dress.tiled(zone, [piece], lambda mesh: dict(triangles=[[(0, 1, 2)]]), taken)
        return {(int(min(q[0] for q in four)), int(min(q[2] for q in four))) for _, positions, *_ in drawn for four in (positions[i:i + 4] for i in range(0, len(positions), 4))}
    assert cells_floored(floored) == {(1, 0), (1, 1), (2, 0), (2, 1)} and cells_floored(set()) == {(2, 0), (2, 1)}


def test_a_cell_the_whole_place_s_floor_piece_covers_is_floored_in_the_second_dress_too(tmp_path, monkeypatch):
    """Mt. Ember's summit (11, 15): a walked cell shut in by rock lay under the first dress's one ground model, which stands at the place's
    corner; only that corner counted as floored, and the second dress left a hole there."""
    import numpy as np
    import unseen
    square = np.array([[[1, 0, 0], [1, 0, 1], [2, 0, 1]], [[1, 0, 0], [2, 0, 1], [2, 0, 0]]], float)
    monkeypatch.setattr(unseen, 'parts', lambda path: [('soil', square)])
    listed = tmp_path / 'models' / 'summit.json'
    listed.parent.mkdir()
    listed.write_text(json.dumps(dict(pieces=[dict(model='pieces/ground.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')])), encoding='utf-8')
    assert (1, 0) in sinnoh_dress.floored_by(str(tmp_path), 'summit')


def test_a_cell_something_stands_on_is_floored_and_gets_no_second_thing(tmp_path, monkeypatch):
    """Trainer Tower's posts (BUG-5e1a7bfa): a free post got the set's own frame over it, a post on the outline no floor under it."""
    put = []
    monkeypatch.setattr(sinnoh_dress, 'props', lambda pieces, mesh_of: ['frame'])
    monkeypatch.setattr(sinnoh_dress, 'stood_on', lambda prop, x, z, floor=0.0: put.append((x, z)) or [])
    monkeypatch.setattr(sinnoh_dress, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(sinnoh_dress, 'stood', lambda surface, world: ([], None))
    monkeypatch.setattr(sinnoh_dress, 'pictured', lambda material: material)
    monkeypatch.setattr(sinnoh_dress, 'role_of', lambda name: 'floor')
    piece = dict(name='floor01', mesh=0, world=None, materials=[dict(name='m')])
    zone = dict(zone='trainer_tower_1f', kind='room', tileset='trainer_tower', cells=['#####', '#..##', '#.#.#', '#...#', '#####'])
    layers = tmp_path / 'layers'
    layers.mkdir()
    tiles = [[0] * 5 for _ in range(5)]
    tiles[2][2], tiles[1][3] = 904, 904      # a post standing free, one joined to the outline
    (layers / 'trainer_tower_1f.json').write_text(json.dumps(dict(tiles=tiles)), encoding='utf-8')
    stood = sinnoh_dress.stood_by(str(tmp_path), 'trainer_tower_1f', zone)
    assert stood == {(2, 2), (3, 1)}
    drawn = sinnoh_dress.tiled(zone, [piece], lambda mesh: dict(triangles=[[(0, 1, 2)]]), things=stood)
    floored = {(int(min(q[0] for q in p[i:i + 4])), int(min(q[2] for q in p[i:i + 4]))) for _, p, *_ in drawn for i in range(0, len(p), 4)}
    assert not put and {(2, 2), (3, 1)} <= floored
    sinnoh_dress.tiled(zone, [piece], lambda mesh: dict(triangles=[[(0, 1, 2)]]))
    assert put == [(2, 2)], 'a free shut cell with nothing on it still wears one of the set\'s things'


def test_out_of_doors_the_second_floor_is_drawn_on_every_face_the_first_one_s_has(monkeypatch):
    """Mt. Ember: laid again from the plan, the second dress's floor left half cells bare that the first one's covered, and the sky showed
    through east of the flight (BUG-5e1a7bf0). Made up: a rim that leans back from a shut cell, its floor reaching half the cell."""
    monkeypatch.setattr(sinnoh_dress, 'props', lambda pieces, mesh_of: [])
    monkeypatch.setattr(sinnoh_dress, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(sinnoh_dress, 'stood', lambda surface, world: ([], None))
    monkeypatch.setattr(sinnoh_dress, 'pictured', lambda material: material)
    monkeypatch.setattr(sinnoh_dress, 'role_of', lambda name: 'floor')
    piece = dict(name='floor01', mesh=0, world=None, materials=[dict(name='m')])
    zone = dict(zone='mountain', kind='route', cells=['.#'], walls=[' r'], heights=[[100, 100]])
    half = [(1.5, 1.0, 0.0), (2.0, 1.0, 0.0), (2.0, 1.0, 1.0)]      # the far half of the shut cell, drawn by the first dress's floor
    drawn = sinnoh_dress.tiled(zone, [piece], lambda mesh: dict(triangles=[[(0, 1, 2)]]), first=[half])
    faces = [[positions[i] for i in t] for _, positions, _, _, triangles in drawn for t in triangles]
    assert faces == [half], faces
