"""Where a cave gate stands: the floor under its feet, and a gate in a mound of its own (BUG-5e1a7bc5). All places made up."""
import made_ground
import make_zone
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
        feet = under_the_feet(cells)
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
