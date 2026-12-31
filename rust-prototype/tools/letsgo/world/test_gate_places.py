"""Where a cave gate stands: the floor under its feet, and a gate in a mound of its own (BUG-5e1a7bc5). All places made up."""
import json

from PIL import Image

import made_ground
import make_zone
import sinnoh_dress
import unseen
from test_gate_maps import FACE, Gates, face

DOOR = 5, FACE


def under_the_feet(cells):
    return [c for c in cells if c[1] <= DOOR[1]]


def test_a_terrace_under_a_gate_s_feet_lies_at_the_door_s_floor():
    """FireRed's cliff climbs in terraces beside a door, and each cell kept its own height under the gate: steps in front of the arch."""
    for raised in ({(6, FACE - 1): 106, (7, FACE - 1): 156, (7, FACE): 106}, {(5, FACE - 1): 131}):
        zone, zones = face({5: 'cave'})
        for (x, z), high in raised.items():
            zone['heights'][z][x] = high
        _, _, cells = make_zone.buildings(zone, zones, Gates(), log=lambda line: None)
        feet = [c for c in under_the_feet(cells) if [c[0], c[1]] in [g[:2] for g in zone['gate_floors']]]      # its way: the legs stand in the rock
        assert set(raised) & set(feet), feet
        laid = made_ground.laid(zone, cells)
        for x, z in feet:
            assert (laid['heights'][z][x], laid['floor'][z][x]) == (31, 's'), ((x, z), laid['heights'][z][x], laid['floor'][z][x])
        tops, faces = made_ground.rock_field(laid)
        assert not [c for c in feet if c in tops or c in faces]
        beside = max(x for x, _ in feet) + 1
        for (x, z), high in raised.items():
            if x >= beside:
                assert laid['heights'][z][x] == high


class Measured(Gates):
    """The gate's body as Let's Go's piece measures, 4.12 cells wide."""

    def building(self, source, to, *cut):
        return 'pieces/gate.glb', set(), (-2.06, -3.16, 2.06, 0.72), 0.0, None


def mound():
    """A mound five columns by five rows ringed by walked sand, the door in the middle of its south row."""
    cells = ['.........'] + ['..#####..'] * 4 + ['..##.##..', '.........']
    walls = [''.join('r' if c == '#' else ' ' for c in row) for row in cells]
    zone = dict(zone='isle', kind='route', width=9, height=7, cells=cells, walls=walls, heights=[[31] * 9 for _ in cells],
                floor=[''.join('s' if c == '.' else ' ' for c in row) for row in cells], floor_kinds={'s': 'sand'},
                doors=[dict(id='isle:door:0', cells=[[4, 5]], to='hole')])
    return zone, {'isle': zone, 'hole': dict(kind='cave')}


def test_a_gate_in_a_mound_leaves_rock_at_both_sides():
    zone, zones = mound()
    rows, _, cells = make_zone.buildings(zone, zones, Measured(), log=lambda line: None)
    [gate] = [r for r in rows if r.get('house')]
    assert gate['scale'][0] == 0.7, gate['scale']
    assert {x for x, z in cells if z <= 5} <= {3, 4, 5}, cells
    zone, zones = face({5: 'cave'})
    rows, _, _ = make_zone.buildings(zone, zones, Measured(), log=lambda line: None)
    assert [r['scale'][0] for r in rows if r.get('house')] == [1]


def stand(zone, cells):
    tops, faces = made_ground.rock_field(made_ground.laid(zone, cells))
    return {**{c: h for c, (h, _) in faces.items()}, **tops}


def test_the_mound_stands_round_its_gate():
    """The walk round a mound held every cell of it low, and the gate stood alone on the sand."""
    zone, zones = mound()
    _, _, cells = make_zone.buildings(zone, zones, Measured(), log=lambda line: None)
    got = stand(zone, cells)
    want = round(0.31 + made_ground.GATE_ROCK * 0.7, 4)
    free = [(u, v) for u in range(2, 7) for v in range(1, 6) if (u, v) not in cells and (u, v) not in ((4, 5), (4, 4), (4, 3))]
    assert free and {c: got.get(c) for c in free} == {c: want for c in free}
    assert all(got.get((u, v), 0) <= 0.32 for u in range(9) for v in (0, 6)), 'the sand ring stays'


def terrace():
    """Tanoby Monean's shape: a mound five wide with its door in the foot, shut sand at both its sides, and the terrace's own rim of rock two
    columns out that joins it across the back: a mass eleven wide."""
    cells = ['.' * 15, '..' + '#' * 11 + '..'] + ['..' + '#' * 11 + '..'] * 4 + ['..##.##.##.##..', '.' * 15]
    walls = [[' '] * 15] + [[' ', ' '] + ['r'] * 11 + [' ', ' ']] + [[' ', ' ', 'r', 'r', 'g', 'r', 'r', 'r', 'r', 'r', 'g', 'r', 'r', ' ', ' '] for _ in range(4)]
    walls += [[' ', ' ', 'r', 'r', ' ', 'r', 'r', ' ', 'r', 'r', ' ', 'r', 'r', ' ', ' '], [' '] * 15]
    walls = [''.join(row) for row in walls]
    zone = dict(zone='isle', kind='route', width=15, height=8, cells=cells, walls=walls, heights=[[131] * 15 for _ in cells],
                floor=[''.join('s' if w in ' g' else ' ' for w in row) for row in walls], floor_kinds={'s': 'sand'},
                doors=[dict(id='isle:door:0', cells=[[7, 6]], to='hole')])
    return zone, {'isle': zone, 'hole': dict(kind='cave')}


def test_a_mound_joined_to_rock_behind_is_still_a_mound():
    """A mound is told by its sides: Monean's is joined to its terrace's rim, the mass was too wide, and its gate stood alone."""
    zone, zones = terrace()
    got = made_ground.mound_of(zone, (7, 6))
    assert got == {(u, v) for u in range(5, 10) for v in range(2, 7) if zone['walls'][v][u] == 'r'}, got
    rows, _, cells = make_zone.buildings(zone, zones, Measured(), log=lambda line: None)
    assert [r['scale'][0] for r in rows if r.get('house')] == [0.7]
    stood = stand(zone, cells)
    want = round(1.31 + made_ground.GATE_ROCK * 0.7, 4)
    free = got - set(cells) - {(7, 5), (7, 4)}
    assert free and {c: stood.get(c) for c in free} == {c: want for c in free}
    assert all(stood.get((u, v), 0) <= 1.32 for u in (4, 10) for v in range(2, 6)), 'the sand strips'
    assert all(stood.get((u, v), 0) < want for u in (2, 3, 11, 12) for v in range(2, 7)), 'the rim'
    assert made_ground.mound_of(mound()[0], (4, 5)) and made_ground.mound_of(face({5: 'cave'})[0], DOOR) is None
    one_side = face({5: 'cave'})[0]
    one_side['walls'] = [row[:6] + ' ' * (len(row) - 6) if z < FACE else row for z, row in enumerate(one_side['walls'])]
    assert made_ground.mound_of(one_side, DOOR) is None, 'a walk at one side only (Kindle Road)'


def test_the_dress_draws_a_state_s_floor_in_that_state(tmp_path):
    """BUG-5e1a7bc1: the dress left a gate's states in the first dress whole, so the shut way's floor at Mt. Ember lay pale among Diamond's
    brown one. A state's floor wears the set's floor on its own faces, in its state; its wall stays the first dress's; the always drawn floor
    holds no face of a state."""
    from test_sinnoh_dress import MESHES, piece
    world = tmp_path
    for folder in ('zones', 'layers', 'models', 'pieces', 'pictures'):
        (world / folder).mkdir()

    def made(name, x):      # a piece of one flat cell of the first dress's rock top
        corners = [(x, 1.0, 1.0), (x + 1, 1.0, 1.0), (x + 1, 1.0, 2.0), (x, 1.0, 2.0)]
        drawn = [(dict(name='first_rock', pictures={'_MainTex': 7}), corners, [(0, 1, 0)] * 4, [(0, 0)] * 4, [(0, 1, 2), (0, 2, 3)])]
        work = tmp_path / ('work_' + name)
        work.mkdir()
        model, settings = sinnoh_dress.as_model(drawn, lambda p: Image.new('RGBA', (8, 8), (200, 190, 180, 255)), str(work))
        data, _ = make_zone.zone_glb(model, settings, make_zone.Pictures(str(world), str(work)), 'piece', {'piece': (0, 0, 8, 4)})
        make_zone.write(str(world / 'pieces' / (name + '.glb')), data)
        return dict(model='pieces/%s.glb' % name, at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')
    plain = made('plain', 1)
    top = dict(made('top', 3), gate=[[3, 1]])
    side = dict(made('side', 3), gate=[[3, 1]], dress='wall')
    opened = dict(made('opened', 5), shown_when=[{'flag': 1, 'set': True}])
    (world / 'models' / 'ember.json').write_text(json.dumps(dict(pieces=[plain, top, side], shown=[opened])), encoding='utf-8')
    cells = ['########', '#......#', '#......#', '########']
    zone = dict(zone='ember', kind='route', origin=[0, 0], width=8, height=4, cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells])
    (world / 'zones' / 'ember.json').write_text(json.dumps(zone), encoding='utf-8')
    (world / 'layers' / 'ember.json').write_text(json.dumps(dict(dress2=dict(set='ruin_room', grade='B'))), encoding='utf-8')
    scene = lambda bundle: ([piece('P_D_004_Floor_01_1F_02', 1)], MESHES.__getitem__, lambda p: Image.new('RGBA', (8, 8), (90, 80, 70, 255)))
    said = []
    assert sinnoh_dress.make(str(world), 'ember', scene, said.append), said
    played = json.loads((world / 'models' / 'ember.json').read_text(encoding='utf-8'))

    def drawn(row):
        parts = unseen.parts(str(world / row['model']))
        return {m for m, _ in parts}, {tuple(round(float(v), 3) for v in p) for _, t in parts for triangle in unseen.stood(t, row) for p in triangle}
    for old, where, mark in ((top, 'pieces', 'gate'), (opened, 'shown', 'shown_when')):
        [new] = [r for r in played[where] if r.get(mark) == old[mark] and r.get('dress') == 'floor']
        worn, points = drawn(new)
        assert points == drawn(old)[1] and all('Floor_01' in m for m in worn), (worn, mark)
    assert all('first_rock' not in m for r in played['pieces'] + played['shown'] if r.get('dress') == 'floor' for m in drawn(r)[0])
    assert side in played['pieces'] and plain not in played['pieces']
    listed = tmp_path / 'models' / 'shut.json'
    listed.write_text(json.dumps(dict(pieces=[top, opened])), encoding='utf-8')
    assert sinnoh_dress.floored_by(str(tmp_path), 'shut') == set() and sinnoh_dress.first_floor(str(tmp_path), 'shut') == []


def test_out_of_doors_the_dress_lays_no_floor_of_its_own(monkeypatch):
    """The dress laid its floor from the zone file, which knows no gate: a sheet at the rock's height across the arch (Mt. Ember (14,24))."""
    monkeypatch.setattr(sinnoh_dress, 'props', lambda pieces, mesh_of: [])
    monkeypatch.setattr(sinnoh_dress, 'repeat_of', lambda *a: 1.0)
    monkeypatch.setattr(sinnoh_dress, 'stood', lambda surface, world: ([], None))
    monkeypatch.setattr(sinnoh_dress, 'pictured', lambda material: material)
    monkeypatch.setattr(sinnoh_dress, 'role_of', lambda name: 'floor')
    piece = dict(name='floor01', mesh=0, world=None, materials=[dict(name='m')])
    zone = dict(zone='mountain', kind='route', cells=['...'], walls=['rrr'], floor=['fff'], floor_kinds={'f': 'ground'})
    mesh = lambda mesh: dict(triangles=[[(0, 1, 2)]])
    face_ = [(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0)]
    said = []
    assert not [m for m in sinnoh_dress.tiled(zone, [piece], mesh, log=said.append) if m[4]], 'no floor of its own'
    assert any('mountain' in line for line in said)
    drawn = sinnoh_dress.tiled(zone, [piece], mesh, first=[face_], log=said.append)
    assert sum(len(t) for *_, t in drawn) == 1


def test_out_of_doors_the_dress_is_handed_the_first_dress_s_floor_faces(monkeypatch, tmp_path):
    """outdoor_floor() is what make() draws the second floor on: with nothing handed over, the dressed place would have no floor."""
    listed = tmp_path / 'models' / 'ember.letsgo.json'
    listed.parent.mkdir()
    floor = dict(model='pieces/floor.glb', at=[0, 0, 0], turn=0, scale=[1, 1, 1], dress='floor')
    listed.write_text(json.dumps(dict(pieces=[floor, dict(floor, model='pieces/wall.glb', dress='wall')])), encoding='utf-8')
    import numpy
    import unseen
    read = []
    face_ = numpy.array([[(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0)]])
    monkeypatch.setattr(unseen, 'parts', lambda path: read.append(path.replace('\\', '/').split('/')[-1]) or [('m', face_)])
    monkeypatch.setattr(unseen, 'stood', lambda t, row: t)
    for kind in ('route', 'town'):
        assert sinnoh_dress.outdoor_floor(str(tmp_path), 'ember', dict(kind=kind)) == [[(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0)]]
    assert read == ['floor.glb', 'floor.glb']
    assert sinnoh_dress.outdoor_floor(str(tmp_path), 'ember', dict(kind='cave')) == []


def test_a_rock_cell_under_a_building_lies_at_its_door_s_height():
    """A house's footprint reaches a rock cell of FireRed whose file height is 0 (the cell north of a tower's base): laid as floor at its
    own height it was a pit beside the floor at the door's (BUG-5e1a7bc1)."""
    cells = ['.........'] + ['..#####..'] * 4 + ['..##.##..', '.........']
    walls = [''.join(' ' for c in row) for row in cells]
    walls[4] = walls[4][:5] + 'r' + walls[4][6:]
    zone = dict(zone='isle', kind='town', width=9, height=7, cells=cells, walls=walls, heights=[[181] * 9 for _ in cells],
                floor=[''.join('s' if c == '.' else ' ' for c in row) for row in cells], floor_kinds={'s': 'sand'},
                doors=[dict(id='isle:door:0', cells=[[4, 5]], to='hut')])
    zone['heights'][4][5] = 0
    _, _, under = make_zone.buildings(zone, {'isle': zone, 'hut': dict(kind='room')}, Measured(), log=lambda line: None)
    assert (5, 4) in under, sorted(under)
    laid = made_ground.laid(zone, under)
    assert (laid['heights'][4][5], laid['floor'][4][5]) == (181, 's')
    half = made_ground.surface(laid, {})
    assert {half[i, j] for i in (10, 11) for j in (8, 9)} == {(1.81, 'sand')}
    assert laid['heights'][5][4] == 181 and zone['heights'][0][0] == 181
