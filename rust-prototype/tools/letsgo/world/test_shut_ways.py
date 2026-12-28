"""A way into a cave wears what FireRed draws on its door cell, and changes when FireRed's script changes that cell. A door cell that is no
hole and nothing walks into as it stands (behaviour 0) is closed rock where it is drawn as the rock beside it, else a door of its own. All
places made up."""
import json
import math
import struct

import added_cells
import made_gates
import made_ground
import make_zone
from test_added_cells import place, zone
from test_gate_maps import FACE, Gates, face
from test_made_ground import unshared
from test_make_zone import folder, part
from world import made_edges

DOOR = 5, FACE

HOLE, HOUSE_DOOR = 0x60, 0x69


def test_a_door_firered_draws_shut_says_how_it_is_drawn():
    """Four doors in one face of rock: a hole, a cell drawn as the rock beside it, a cell with a drawing of its own, a house's door."""
    rows = ['##########', '#.#.#.#.##', '..........']
    doors = [dict(id='made_up:door:%d' % n, cells=[[x, 1]], to='cave%d' % n) for n, x in enumerate((1, 3, 5, 7))]
    doors.append(dict(id='made_up:door:4', cells=[[2, 2]], to='beyond', dir='north'))
    fm = place(['    '.ljust(10)] * 3, {(1, 1): HOLE, (7, 1): HOUSE_DOOR}, metatiles={(2, 1): 0x359, (3, 1): 0x359, (4, 1): 0x071, (5, 1): 0x357, (6, 1): 0x071})
    got = added_cells.table(fm, dict(zone(rows), doors=doors))
    assert got['shut_ways'] == [[3, 1, 'rock'], [5, 1, 'door']]
    assert 'shut_ways' not in added_cells.table(fm, dict(zone(rows), doors=doors[:1]))


FLAG = [{'flag': 1, 'set': True}]


def shut_rock():
    zone, zones = face({DOOR[0]: 'cave'})
    zone['shut_ways'] = [[DOOR[0], DOOR[1], 'rock']]
    return zone, zones


def test_a_way_firered_draws_as_rock_is_rock_while_shut():
    zone, zones = shut_rock()
    ways = []
    rows, _, _ = make_zone.buildings(zone, zones, Gates(), shuts={DOOR: FLAG}, rock_ways=ways)
    by = {r['model']: r for r in rows}
    assert by['pieces/gate.glb']['shown_when'] == by['pieces/dark.glb']['shown_when'] == FLAG
    [(door, when, under)] = ways      # the way, its gate's flag and the cells under the gate: the shut ground is made with nothing laid there
    assert door == DOOR and when == FLAG and (DOOR[0], DOOR[1]) in under and all(z <= DOOR[1] for _, z in under)
    zone, zones = face({DOOR[0]: 'cave'})
    ways = []
    rows, _, _ = make_zone.buildings(zone, zones, Gates(), shuts={DOOR: FLAG}, rock_ways=ways)
    assert not any('shown_when' in r or 'gate' in r for r in rows) and not ways, 'a hole FireRed draws: the gate as it was'
    lines = []
    zone, zones = shut_rock()
    rows, _, _ = make_zone.buildings(zone, zones, Gates(), log=lines.append, rock_ways=ways)
    assert not any('shown_when' in r or 'gate' in r for r in rows) and not ways and any('no gate' in line for line in lines)


def test_each_state_of_a_shut_way_is_one_whole_ground(monkeypatch):
    """BUG-5e1a7bc1: the rock over Mt. Ember's shut way was the shut ground cut to the gate's cells and laid OVER the open ground: the two
    differ well past those cells, a trench half a cell wide round it showed the floor under the gate. Drawn now: one ground everywhere the
    two are the same, the open one's inside their box while the way is open, the shut one's while it is shut."""
    zone, zones = shut_rock()
    for x in (2, 3, 7, 8):
        for z in (DOOR[1] - 1, DOOR[1]):
            zone['heights'][z][x] += 100      # a terrace a step up at each side of the door
    ways = []
    _, _, cells = make_zone.buildings(zone, zones, Gates(), shuts={DOOR: FLAG}, rock_ways=ways, log=lambda line: None)
    models = {}

    def piece(world, model, donor, zone):
        name = 'pieces/%d.glb' % len(models)
        models[name] = model
        return dict(model=name, dress=True), {name}
    monkeypatch.setattr(make_zone, 'made_piece', piece)
    donor = (dict(textures=[], materials=[dict(name='rock')]), [], None)
    dress = dict(ground=[(donor, {role: (0, None, 1.0) for role in ('ground', 'wall', 'lid', 'shore', 'pit')})])
    drawn, _ = make_zone.grounds_of('', zone, dress, under=set(cells), ways=ways)
    whole, _ = make_zone.ground_of_place('', zone, dress, under=set(cells))

    def tris(rows):
        placed = lambda bone, point, normal=False: list(point) if normal else [v / made_ground.UNITS for v in point]
        return [tuple(f[6]) for r in rows for f in made_edges.faced(models[r['model']], placed, '')
                if min(math.dist(p, q) for p, q in zip(f[6], f[6][1:] + f[6][:1])) > 1e-4]      # (a cut leaves slivers of no length)
    shut, opened = [r for r in drawn if 'shown_when' not in r], [r for r in drawn if 'gate' not in r]
    assert [r for r in drawn if r.get('gate') == [list(DOOR)]] and [r for r in drawn if r.get('shown_when') == FLAG]
    width, deep = len(zone['cells'][0]), len(zone['cells'])
    inside = (0.01, 0.01, width - 0.01, deep - 0.01)
    assert not unshared(tris(shut), inside), 'shut: one whole ground'
    assert len(unshared(tris(opened), inside)) <= len(unshared(tris(whole), inside)) + 0, 'open: nothing opens that the whole open ground does not'
    pts = [p for t in tris([r for r in drawn if 'gate' in r or 'shown_when' in r]) for p in t]
    x0, x1, z0, z1 = min(p[0] for p in pts), max(p[0] for p in pts), min(p[2] for p in pts), max(p[2] for p in pts)
    for t in tris([r for r in drawn if 'gate' not in r and 'shown_when' not in r]):
        x, z = sum(p[0] for p in t) / 3, sum(p[2] for p in t) / 3
        assert not (x0 + 0.01 < x < x1 - 0.01 and z0 + 0.01 < z < z1 - 0.01), 'two grounds on one spot at %s' % ((x, z),)
    # R15: every cell walked stands walked in both states, on the same floor, and the walk itself is the zone's own, untouched
    def floors(rows):
        out = {}
        for t in tris(rows):
            if max(p[1] for p in t) - min(p[1] for p in t) > 1e-3:
                continue
            for x in range(width):
                for z in range(deep):
                    u, v = x + 0.5, z + 0.5
                    side = [(b[0] - a_[0]) * (v - a_[2]) - (b[2] - a_[2]) * (u - a_[0]) for a_, b in zip(t, t[1:] + t[:1])]
                    if all(n >= -1e-6 for n in side) or all(n <= 1e-6 for n in side):
                        out[x, z] = max(out.get((x, z), -9.0), round(t[0][1], 3))
        return out
    walked = [(x, z) for z, row in enumerate(zone['cells']) for x, c in enumerate(row) if c not in '#~ ']
    whole_floor, shut_floor, open_floor = floors(whole), floors(shut), floors(opened)
    assert [c for c in walked if c in whole_floor and open_floor.get(c) != whole_floor[c]] == [], 'open: the walk\'s floor as it was'
    assert [c for c in walked if c != DOOR and c in whole_floor and shut_floor.get(c) != whole_floor[c]] == [], 'shut: every walked cell but the way itself'


def test_the_written_place_keeps_a_shut_way_s_gate_for_when_it_opens(tmp_path, monkeypatch):
    materials = [dict(name=n, shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={}) for n in ('cavegate01',)]

    def shape(corners):
        data = b''.join(struct.pack('<3f2f', x * 100, y * 100, z * 100, 0, 0) for x, y, z in corners)
        return dict(polys=[dict(material=0, faces=list(range(len(corners))))], attrs=[dict(type=0, fmt=0, count=3), dict(type=3, fmt=0, count=2)], data=data)
    wall = [(3.9, 0, 5), (7.1, 0, 5), (3.9, 2, 5), (7.1, 0, 5), (7.1, 2, 5), (3.9, 2, 5)]
    model = dict(textures=['leaf'], materials=materials, bones=[dict(part(), name='a_combldg_cave_gate01')], meshes=[shape(wall)], groups=[dict(bone=0, mesh=0)])
    settings = [dict(name='cavegate01', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='leaf', sampler={})])]
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, src, work: (model, settings, folder(tmp_path / 'tex', leaf=(40, 120, 40, 255))))
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'layers').mkdir()
    write = lambda name, **z: (tmp_path / 'zones' / (name + '.json')).write_text(json.dumps(dict(zone=name, origin=[0, 0], **z)))
    write('road010_1', width=20, height=12, source=dict(pack='made/up'), doors=[dict(id='road010_1:door:0', cells=[[5, 5]], to='r010d0101')])
    write('road001', width=20, height=12, source=dict(pack='made/up'))
    cells = ['#' * 12] * 7 + ['#..........#', '#' * 12]
    cells[6] = '######.#####'
    write('isle', kind='route', width=12, height=9, cells=cells, shut_ways=[[6, 6, 'rock']], doors=[dict(id='isle:door:0', cells=[[6, 6]], to='isle_cave', dir=None)])
    write('isle_cave', kind='cave', width=1, height=1, cells=['.'])
    (tmp_path / 'layers' / 'isle.json').write_text(json.dumps(dict(gates=[dict(cells=[[6, 6]], make='rock_barrier', opens=FLAG)])))
    assert 'isle' in make_zone.make_world('no romfs', str(tmp_path), str(tmp_path), log=print)
    got = json.loads((tmp_path / 'models' / 'isle.json').read_text())
    assert [r for r in got['pieces'] if r.get('house')] == []
    assert [r['shown_when'] for r in got['shown'] if r.get('house')] == [FLAG]


def test_the_plug_is_the_face_with_no_door():
    zone, zones = face({DOOR[0]: 'cave'}, above=50)
    make_zone.buildings(zone, zones, Gates(), log=lambda line: None)
    shut = made_ground.shut_face(zone, DOOR)
    assert not shut['mouths'] and not shut['mouth_boxes'] and not shut['mouth_darks']
    x, z = DOOR
    assert shut['cells'][z][x] == '#' and shut['walls'][z][x] == 'r' and shut['heights'][z][x] == shut['heights'][z][x - 1]
    whole = dict(shut, cells=['#' * len(zone['cells'][0])] * (z + 1) + zone['cells'][z + 1:], walls=['r' * len(zone['cells'][0])] * (z + 1) + zone['walls'][z + 1:],
                 floor=[' ' * len(zone['cells'][0])] * (z + 1) + zone['floor'][z + 1:], doors=[])
    tops = lambda zone: {c: (made_ground.rock_field(made_ground.laid(zone))[0].get(c) or made_ground.rock_field(made_ground.laid(zone))[1].get(c, (None,))[0]) for c in
                         [(x + a, z - b) for a in (-2, -1, 0, 1, 2) for b in (0, 1, 2)]}
    assert tops(shut) == tops(whole) and None not in tops(shut).values()
    assert zone['cells'][z][x] == '.' and zone['mouths'], 'the zone itself is as it was: opened, the way is there'


def test_nothing_of_the_plug_lies_past_its_cells():
    slab = made_gates.built('dress_floor', [(0, (0.0, 6.0, -0.02, 0.0, 0.0, 6.0), (0.0, 0.0, 1.0, 1.0))], ['t'], [dict(name='rock')])
    got = make_zone.within(slab, (1.0, 4.0, 2.0, 5.0))
    pts = [p for f in made_edges.faced(got, lambda bone, p, normal=False: list(p) if normal else [v / made_ground.UNITS for v in p], '') for p in f[6]]
    assert min(p[0] for p in pts) == 1.0 and max(p[0] for p in pts) == 4.0 and min(p[2] for p in pts) == 2.0 and max(p[2] for p in pts) == 5.0


def mound():
    """A mound five wide and four deep in a pond, a door in its foot row between two cells FireRed draws a post on, a walk south of it."""
    cells = ['~' * 11] + ['~~~#####~~~'] * 3 + ['~~~##.##~~~', '~~~~~.~~~~~']
    walls = [' ' * 11] + ['   rrrrr   '] * 3 + ['   rw wr   ', ' ' * 11]
    zone = dict(zone='pond', kind='route', width=11, height=6, cells=cells, walls=walls, heights=[[0] * 11 for _ in cells],
                floor=[' ' * 11] * 4 + ['     p     '] * 2, floor_kinds={'p': 'path'}, doors=[dict(id='pond:door:0', cells=[[5, 4]], to='hole')], shut_ways=[[5, 4, 'door']])
    return zone, {'pond': zone, 'hole': dict(kind='cave')}


class Posts(Gates):
    def by_rule(self, kind, length=1):
        return 'pieces/%s.glb' % kind, set(), 0, True


def test_a_door_in_a_mound_gets_no_gatehouse():
    zone, zones = mound()
    rows, _, _ = make_zone.buildings(zone, zones, Posts(), shuts={(5, 4): FLAG})
    assert not any(r.get('house') for r in rows) and 'mouths' not in zone and zone['mound_doors'] == [[5, 4]]
    [dark] = [r for r in rows if r.get('way') == 'pond:door:0']
    assert dark['model'] == 'pieces/dark.glb' and dark['scale'][0] == 1.0 and dark['scale'][1] * make_zone.DARK_TALL <= make_zone.SLAB_TALL + 1e-3
    assert dark['at'][0] == 5.5 and dark['at'][2] == 3.5
    assert zone['mouth_boxes'] == [[5.0, 6.0, 0.0, make_zone.SLAB_TALL, 3.0, 4.02]] and zone['mouth_darks'] == [3.0]


def test_the_rock_behind_a_mound_s_door_stands_over_its_slab():
    """Its dark is as tall as the slab; over rock a cell high its roof stood out of the mound, a black hole over the door (BUG-5e1a7bc5,
    Ruin Valley)."""
    zone, zones = mound()
    make_zone.buildings(zone, zones, Posts(), shuts={(5, 4): FLAG})
    got = stand(zone)
    assert all(got[u, 3] >= make_zone.SLAB_TALL + 0.05 for u in range(3, 8)), {u: got.get((u, 3)) for u in range(3, 8)}
    assert all(got[u, 3] <= 2.4 for u in range(3, 8)), 'a mound, not a tower'


def test_a_post_stands_at_each_side_of_a_mound_s_door():
    zone, zones = mound()
    rows, _, taken = make_zone.buildings(zone, zones, Posts())
    posts = [r for r in rows if r['model'] == 'pieces/stone_post.glb']
    assert sorted((r['at'][0], r['at'][2]) for r in posts) == [(4.5, 4.65), (6.5, 4.65)] and {(4, 4), (6, 4)} <= taken
    boxes = [b for _, b in made_gates.parts('stone_post', 1)]
    assert 1.4 <= max(b[3] for b in boxes) <= 1.6 and max(b[1] - b[0] for b in boxes) == 0.7
    lawn = dict(zone, cells=['.....', '..#..', '.....'], walls=['     ', '  w  ', '     '], width=5, height=3)
    assert {c for group, _, _, _ in make_zone.boulder_blocks(dict(lawn, shut_ways=[])) for c in group} == {(2, 1)}
    assert not make_zone.boulder_blocks(dict(lawn, shut_ways=[[1, 1, 'door']]))


def beach(north=(), size=1.0):
    """A face of shut rock thirty wide over a sand walk, a cave gate of `size` on door cell (15,7), its body the real piece's own box."""
    cells = list(north) + ['#' * 30] * (7 - len(north)) + ['#' * 15 + '.' + '#' * 14, '.' * 30]
    x, z = 15, 7
    mid, back, front = x + 1.0, z + 0.5 - 3.66 * size, z + 0.5 - 1.25 * size
    heights = [[31] * 30 for _ in cells]
    return dict(zone='made', kind='town', cells=cells, walls=['r' * 30 if set(row) == {'#'} else ''.join('r' if c == '#' else ' ' for c in row) for row in cells],
                heights=heights, floor=[' ' * 30] * 7 + [''.join('s' if c == '.' else ' ' for c in row) for row in cells[7:]], floor_kinds={'s': 'sand'},
                mouths=[[x, z]], mouth_bodies=[[mid - 2.56 * size, mid + 1.56 * size, back, front, size, x, z]])


def stand(zone):
    tops, faces = made_ground.rock_field(zone)
    return {**{c: h for c, (h, _) in faces.items()}, **tops}


def test_the_rock_round_a_gate_rises_round_it_and_no_further():
    got = stand(beach())
    high = round(0.31 + made_ground.GATE_ROCK, 4)
    assert {(u, v): got[u, v] for u in range(12, 19) for v in (3, 4, 5) if (u, v) != (15, 5)} == {(u, v): high for u in range(12, 19) for v in (3, 4, 5) if (u, v) != (15, 5)}
    assert all(got[u, v] < 1.4 for u in (11, *range(19, 30)) for v in (3, 4, 5, 6)), 'and no further'
    assert all(got[u, v] < 1.4 for u in (12, 18) for v in (6, 7)), "the feet's rows keep their height"
    small = stand(beach(size=0.7))
    assert small[14, 4] == round(0.31 + made_ground.GATE_ROCK * 0.7, 4) and small[11, 4] < 1.4 and small[13, 4] >= 1.5
    walk = ['#' * 30, '#' * 12 + '.' + '#' * 17]
    assert stand(beach(north=walk))[12, 3] < 1.4, 'a walk close north keeps that cell low'
    tops, faces = {}, {(12, 3): (3.0, 'rock')}
    made_ground.stood_behind_mouths(beach(), {(12, 3)}, tops, faces)
    assert tops == {(12, 3): 3.0}, 'rock higher than the collar stays'


def test_a_mound_s_post_is_white_stone_capped_as_firered_draws_it():
    """FireRed's two posts (tiles 0x32e, 0x367): a pale blue-grey shaft, a dark band under a near-white round cap."""
    parts = made_gates.parts('stone_post', 1)
    top = {name: max(b[3] for n, b in parts if n == name) for name, _ in parts}
    assert top['post_cap'] > top['post_band'] > top['post_stone'] > 1.0
    light = lambda name: sum(made_gates.OWN[name][:3])
    assert light('post_cap') > light('post_stone') > light('post_band') and light('post_cap') > 660


def lidded(high, size=1.0, south=0.0, rows=None):
    """(tops, faces) after the rise round a gate on the door (6, 8) of a face of rock `high` over its floor; `rows`: cells that differ."""
    x, z = 6, 8
    cells = ['#' * 13] * z + ['#' * 6 + '.' + '#' * 6, '.' * 13]
    x0, x1, rear, arch, *_ = made_ground.gate_body(x, z, size)
    zone = dict(cells=cells, heights=[[0] * 13 for _ in cells], mouths=[[x, z]], mouth_bodies=[[x0, x1, rear + south, arch + south, size, x, z]])
    rock = [(u, v) for v, row in enumerate(cells) for u, c in enumerate(row) if c == '#' and not (v >= z - 1 and 4 <= u <= 8) and (u, v) != (x, z - 2)]
    tops = {c: (rows or {}).get(c, high) for c in rock}
    made_ground.stood_behind_mouths(zone, rock, tops, {})
    return tops


def test_no_rock_stands_on_a_gate_s_lid():
    tops = lidded(3.0)
    assert [tops[u, 6] for u in (4, 5, 7, 8)] == [made_ground.GATE_ROCK] * 4, 'the front of the lid is bare'
    assert [tops[u, 5] for u in range(4, 9)] == [made_ground.GATE_OVER] * 5, 'one level sheet over its rear'
    assert [tops[u, 4] for u in range(4, 9)] == [3.0] * 5 and tops[3, 5] == tops[9, 5] == 3.0, 'the cliff behind and beside'
    assert 2.37 < made_ground.GATE_OVER <= 2.5


def test_one_high_cell_makes_the_whole_sheet():
    """Mt. Ember (14,24): uneven rock under the lid stood as blocks on its roof."""
    tops = lidded(1.0, rows={(8, 6): 5.0, (4, 5): 5.0})
    assert [tops[u, 5] for u in range(4, 9)] == [made_ground.GATE_OVER] * 5
    assert [tops[u, 6] for u in (4, 5, 7, 8)] == [made_ground.GATE_ROCK] * 4


def test_a_low_gate_keeps_its_bare_lid():
    tops = lidded(1.0)
    assert [tops[u, v] for v in (5, 6) for u in (4, 5, 7, 8)] == [made_ground.GATE_ROCK] * 8


def test_the_sheet_follows_the_gate_s_size():
    """Mt. Ember (39,19): size 0.7 stood 0.85 south, one row of cells under the lid's rear."""
    tops = lidded(2.0, size=0.7, south=0.85)
    assert tops[5, 6] == round(made_ground.GATE_OVER * 0.7, 4)


def test_the_plug_stands_at_the_cliff_s_height_over_a_capped_gate():
    x, z = DOOR
    zone = dict(cells=['#' * 12] * z + ['#' * x + '.' + '#' * (11 - x)], walls=['r' * 12] * z + ['r' * x + ' ' + 'r' * (11 - x)],
                heights=[[0] * 12 for _ in range(z + 1)], mouths=[[x, z]], mouth_bodies=[made_ground.gate_body(x, z)])
    assert not made_ground.shut_face(zone, DOOR)['mouth_bodies'], 'while the way is shut there is no gate: no rise and no cap'
