"""Tanoby's seven fronts: FireRed builds them of yellow brick, so no Let's Go gatehouse stands there (BUG-5e1a7c0b, R15).
All places made up."""
import added_cells
import made_edges
import made_gates
import made_ground
import make_zone
from test_added_cells import place, zone as made
from test_gate_places import Measured, mound, stand

TEMPLE = ('primary/general', 'secondary/sevii_islands_67')


class Ruled(Measured):
    def by_rule(self, kind, length=1):
        return 'pieces/%s.glb' % kind, set(), 0, True


def fronted():
    zone, zones = mound()
    zone['fronts'] = [[4, 5, 'temple', [[3, 5], [5, 5]]]]
    return zone, zones


def test_a_temple_door_says_its_front_and_its_pillars():
    for tiles in ((0x2E0, 0x2E1, 0x2E2), (0x33C, 0x33D, 0x33E)):
        fm = place(['XXX'], {(1, 0): 0x60}, metatiles={(x, 0): t for x, t in enumerate(tiles)}, tilesets=TEMPLE)
        born = dict(made(['#.#']), doors=[dict(id='made_up:door:0', cells=[[1, 0]], to='hole')])
        assert added_cells.table(fm, born)['fronts'] == [[1, 0, 'temple', [[0, 0], [2, 0]]]]
    fm = place(['XXX'], {(1, 0): 0x60}, metatiles={(1, 0): 0xA9}, tilesets=TEMPLE)
    assert 'fronts' not in added_cells.table(fm, born)


def named(kind, material):
    return sorted(b for name, b in made_gates.parts(kind, 1) if name == material)


def test_the_temple_front_is_three_wide_with_a_doorway():
    front = made_gates.parts('temple_front', 1)
    boxes = [b for _, b in front]
    assert min(b[0] for b in boxes) == -1.5 and max(b[1] for b in boxes) == 1.5
    assert not [b for b in boxes if b[0] < 0.5 and b[1] > -0.5 and b[2] < 1.48 and b[3] > 0], 'the doorway stays open'
    top = sorted(b for b in boxes if b[3] == 3.5)
    assert max(b[3] for b in boxes) == 3.5 and len(top) == 2 and top[0][1] == -0.2 and top[1][0] == 0.2, 'a notch in the top'
    wide = [max(b[1] for b in boxes if b[2] == y) - min(b[0] for b in boxes if b[2] == y) for y in (1.65, 2.4, 2.95)]
    assert wide == sorted(wide, reverse=True) and len(set(wide)) == 3, wide
    [ledge] = named('temple_front', 'temple_ledge')
    assert ledge[2:4] == (1.5, 1.65) and ledge[5] > 0, 'the cornice stands proud'
    windows = named('temple_front', 'temple_lattice')
    assert [(round((b[0] + b[1]) / 2, 2), round(b[1] - b[0], 2), round(b[3] - b[2], 2)) for b in windows] == [(-1.25, 0.3, 0.6), (1.25, 0.3, 0.6)]
    assert min(b[4] for _, b in front) == -1.0, 'one cell into the mound'
    for kind in ('temple_front', 'temple_pillar', 'temple_steps'):
        assert made_gates.own(kind, 1)[0]['meshes']


def test_the_pillars_stand_in_the_inner_halves_of_their_cells():
    zone, zones = fronted()
    rows, _, _ = make_zone.buildings(zone, zones, Ruled(), log=lambda line: None)
    assert sorted(r['at'] for r in rows if r['model'] == 'pieces/temple_pillar.glb') == [[3.75, 0.31, 5.25], [5.25, 0.31, 5.25]]
    boxes = [b for _, b in made_gates.parts('temple_pillar', 1)]
    assert (min(b[0] for b in boxes), max(b[1] for b in boxes), max(b[3] for b in boxes)) == (-0.25, 0.25, 1.5)
    assert min(b[4] for b in boxes) == -0.25, 'its north side on the face'
    [foot], [shaft] = named('temple_pillar', 'temple_foot'), named('temple_pillar', 'temple_shaft')
    assert foot[2:4] == (0.0, 0.5) and shaft[2:4] == (0.5, 1.5)


def test_three_steps_lead_into_a_temple_s_doorway():
    zone, zones = fronted()
    rows, _, _ = make_zone.buildings(zone, zones, Ruled(), log=lambda line: None)
    assert [r['at'] for r in rows if r['model'] == 'pieces/temple_steps.glb'] == [[4.5, 0.31, 5]]
    steps = sorted((b for _, b in made_gates.parts('temple_steps', 1)), key=lambda b: b[3])
    assert [(b[0], b[1], b[3]) for b in steps] == [(-0.5, 0.5, 0.15), (-0.5, 0.5, 0.3), (-0.5, 0.5, 0.45)]
    assert [b[5] for b in steps] == [0.45, 0.3, 0.15] and {b[4] for b in steps} == {0.0}, 'the door cell\'s middle is clear'


def test_a_temple_door_gets_a_brick_front_and_no_gatehouse():
    zone, zones = fronted()
    rows, _, cells = make_zone.buildings(zone, zones, Ruled(), log=lambda line: None)
    assert not [r for r in rows if r.get('house')], 'no gatehouse'
    [face] = [r for r in rows if r['model'] == 'pieces/temple_front.glb']
    # BUG-5e1a7c0b, the second look: the mound's face lies on the door row's north edge. The brick stands proud of it (coplanar, the rock
    # showed through the front), and the mouth's cut takes it (else it walled up the dark doorway)
    assert face['at'] == [4.5, 0.31, 5.02]
    assert len([r for r in rows if r['model'] == 'pieces/temple_pillar.glb']) == 2
    [way] = [r for r in rows if r.get('way')]
    assert way['scale'][0] == 1.0
    assert zone['mouth_boxes'] == [[4.0, 5.0, 0.31, round(0.31 + make_zone.SLAB_TALL, 4), 4.0, 5.02]]
    assert not zone.get('mouths') and zone['mound_doors'] == [[4, 5]]
    assert {(3, 5), (5, 5)} <= cells
    laid = made_ground.laid(zone, cells)
    assert [laid['heights'][5][x] for x in (3, 5)] == [31, 31]
    plain, zones = mound()
    rows, _, _ = make_zone.buildings(plain, zones, Ruled(), log=lambda line: None)
    assert [r['scale'][0] for r in rows if r.get('house')] == [0.7]


def test_the_mound_round_a_temple_front_stands_whole():
    """The walk close north held the rock low, as it did round a gate."""
    zone, zones = fronted()
    _, _, cells = make_zone.buildings(zone, zones, Ruled(), log=lambda line: None)
    got = stand(zone, cells)
    want = round(0.31 + made_ground.GATE_ROCK, 4)
    free = [(u, v) for u in range(2, 7) for v in range(1, 5) if (u, v) not in cells and zone['walls'][v][u] == 'r']
    assert free and {c: got.get(c) for c in free} == {c: want for c in free}
    assert all(got.get((u, v), 0) <= 0.32 for u in range(9) for v in (0, 6)), 'the sand ring stays'
    assert all(got.get(c, 0) <= 0.32 for c in ((3, 5), (5, 5)))


def test_the_mound_s_face_does_not_wall_up_a_temple_s_doorway():
    zone, zones = fronted()
    make_zone.buildings(zone, zones, Ruled(), log=lambda line: None)
    units = made_ground.UNITS
    face = [[x, y, 5.0] for x, y in ((4.0, 0.31), (5.0, 0.31), (5.0, 1.7), (4.0, 1.7))]
    model = made_ground.model_of({'wall': [face]}, {'wall': (0, None, 1.0)}, {'textures': [], 'materials': [{'name': 'rock'}]})
    cut = make_zone.clear_of_gates(model, zone)
    cells = lambda bone, point, normal=False: list(point) if normal else [v / units for v in point]
    over = [p for f in made_edges.faced(cut, cells, '') for p in f[6] if p[1] > 0.33]
    assert not over, 'the face on the mouth plane stays: %s' % over[:4]
