"""Rock stairs past a way out are one kind of flight (BUG-5e1a7bc7, BUG-5e1a7bdb; reports/rock-stairs-design-1228.md): nothing stands on
them, the zone carries their heights, the ground behind lies at their far end and the ring closes beside them. All places made up."""
from world import added_cells, made_ground, make_zone

CUTS = {part: ('pieces/%s.glb' % part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}
LIGHT = (750, 775, 825, 875, 925, 975, 1000)


def cliff(n=5, **more):
    """A walk at the foot, a door north on the foot cell, `n` shut cells above it floored as stairs with no wall letter, rock at both sides,
    one walked cell above that nothing leads to."""
    cells = ['#.#'] + ['###'] * n + ['...']
    walls = ['r r'] + ['r r'] * n + ['   ']
    floor = ['   '] + [' x '] * n + ['   ']
    return dict(dict(zone='z', kind='route', cells=cells, walls=walls, floor=floor, floor_kinds={'x': 'stairs'},
                     heights=[[750] * 3 for _ in cells], doors=[dict(id='z:door:0', cells=[[1, n + 1]], dir='north')]), **more)


def raised(zone, n=5):
    heights = [list(r) for r in zone['heights']]
    heights[0] = [750 + 50 * n] * 3
    for k in range(n):
        heights[n - k] = [heights[n - k][0], 775 + 50 * k, heights[n - k][2]]
    return dict(zone, heights=heights)


def flight(n=5):
    return {(1, z) for z in range(1, n + 1)}


def on_flight(rows):
    return [r for r in rows if r['model'] == 'pieces/w.glb' and (int(r['at'][0]), int(r['at'][2])) in flight()]


def test_no_wall_piece_on_any_flight_cell():
    dress = dict(stairs=CUTS, floor={'x': 'pieces/f.glb'}, wall='pieces/w.glb')
    assert not on_flight(make_zone.dressed(cliff(), dress, ground=False))
    assert not on_flight(make_zone.dressed(cliff(), dict(dress, wall_scale=0.5, wall_lift=0.1), ground=False))
    summit = dict(zone='z', kind='cave', sky=True, cells=['##.##', '#####', '#####'], floor=['     ', ' xxx ', ' xxx '], floor_kinds={'x': 'stairs'},
                  doors=[dict(id='z:door:0', cells=[[2, 0]], dir='south')])
    rows = make_zone.dressed(summit, dress, ground=False)
    assert not [r for r in rows if r['model'] == 'pieces/w.glb' and int(r['at'][2]) in (1, 2) and int(r['at'][0]) in (1, 2, 3)]


def test_a_shut_flight_has_heights_and_a_landing():
    zone = cliff()
    heights = {(x, z): 750 for z, row in enumerate(zone['cells']) for x in range(len(row))}
    walls = ['r r'] + ['r r'] * 5 + ['   ']
    walls[0] = 'r w'
    got = added_cells._lying_heights(zone['cells'], walls, flight(), heights, {(1, 0)})
    assert [got[1, z] for z in (5, 4, 3, 2, 1)] == [775, 825, 875, 925, 975]
    assert got[1, 0] == got[2, 0] == 1000
    assert (0, 3) not in got and (0, 0) not in got
    south = added_cells._lying_heights(['...', '###', '###', '###', '###'], ['   ', 'r r', '   ', '   ', '   '], {(1, 1)}, {(1, 0): 750}, set())
    assert south[1, 1] == 725 and south[1, 2] == south[1, 3] == 700
    wide = added_cells._lying_heights(['#.#', '###', '###', '...'], ['r r', '   ', '   ', '   '], {(x, z) for x in range(3) for z in (1, 2)},
                                      {(x, 3): 750 for x in range(3)}, {(1, 0)})
    assert [wide[x, 2] for x in range(3)] == [775] * 3 and [wide[x, 1] for x in range(3)] == [825] * 3


def test_a_flight_up_a_cliff_rises_by_the_cliff():
    half = made_ground.surface(raised(cliff()), {'r': 1.0})
    rows = [half[2, j][0] for j in range(2, 12)]      # cells 1 to 5, north half first
    assert rows == sorted(rows, reverse=True) and len(set(rows)) == 10, rows
    assert abs(rows[0] - rows[-1] - 2.25) < 0.01, rows
    assert abs(half[2, 1][0] - 10.0) < 0.01 and abs(half[2, 12][0] - 7.5) < 0.01


def test_the_walls_beside_a_flight_close_to_its_steps():
    zone = raised(cliff())
    _, faces = made_ground.rock_field(zone)
    for z in range(1, 6):
        for x in (0, 2):
            assert faces[x, z][0] >= zone['heights'][z][1] / 100 + 0.25 - 0.01, (x, z, faces[x, z])


def test_every_flight_cell_wears_a_whole_step():
    rows = make_zone.dressed(raised(cliff()), dict(stairs=CUTS, floor={'x': 'pieces/f.glb'}, wall='pieces/w.glb'), ground=False)
    steps = [r for r in rows if r['model'].startswith('pieces/narrow')]
    assert len(steps) == 10 and all(r['scale'][1] == 1 for r in steps), steps
    assert sorted({r['at'][1] for r in steps}) == [7.535, 8.035, 8.535, 9.035, 9.535]


def test_the_ring_closes_beside_a_lower_cell():
    quads = make_zone.ring_rock({(0, -1): 2.0, (1, -1): 2.0}, lambda x, z: {(0, 0): 2.0, (1, 0): 1.0}.get((x, z)))['wall']
    wall = [q for q in quads if all(p[2] == 0 for p in q)]
    assert sorted({p[0] for q in wall if q[0][1] == 1.0 for p in q}) == [0, 1, 2], wall
