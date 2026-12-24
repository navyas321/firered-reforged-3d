"""The made ground of an added place (made_ground.py), on a made-up place: a mesa of rock, a raised floor behind a ledge, rock stairs and a pond."""
import struct

import made_ground

# 6 x 4: a mass of rock north, a raised floor with a ledge and stairs down, a pond south. Heights in hundredths, as the cell table writes them.
ZONE = {'kind': 'route', 'width': 6, 'height': 4,
        'cells': ['##.#..', '..vv..', '......', '~~.#~~'],
        'walls': ['rr t  ', '      ', '      ', '   r  '],
        'heights': [[181, 181, 81, 81, 81, 81], [81, 81, 81, 81, 81, 81], [31, 31, 56, 31, 31, 31], [0, 0, 31, 31, 0, 0]],
        'floor': ['  g gg', 'ggggss', 'ggxggg', 'ggg ss'],
        'floor_kinds': {'g': 'grass', 's': 'sand', 'x': 'stairs'}}
TOPS = {'r': 1.0}


def at(faces, x, z):
    """[(role, height)] of the flat faces lying over the point."""
    found = []
    for role, quads in faces.items():
        for q in quads:
            xs, ys, zs = zip(*q)
            if max(ys) - min(ys) < 1e-9 and min(xs) < x < max(xs) and min(zs) < z < max(zs):
                found.append((role, ys[0]))
    return found


def over(faces, x, z):
    """[role] of the faces, flat or leaning, that lie over the point (seen from straight above)."""
    side = lambda a, b: (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0])
    found = []
    for role, quads in faces.items():
        for q in quads:
            for tri in ((q[0], q[1], q[2]), (q[0], q[2], q[3])):
                turns = [side(tri[n], tri[(n + 1) % 3]) for n in range(3)]
                if all(t > 1e-9 for t in turns) or all(t < -1e-9 for t in turns):
                    found.append(role)
    return found


def walls(faces):
    for role, quads in faces.items():
        for q in quads:
            xs, ys, zs = zip(*q)
            if max(ys) - min(ys) > 1e-9:
                yield role, q


def test_every_side_between_two_heights_is_closed():
    faces = made_ground.faces(ZONE, TOPS)
    wide, deep = ZONE['width'] * 2, ZONE['height'] * 2
    high = {}
    for j in range(deep):
        for i in range(wide):
            for dx, dz in ((0.13, 0.07), (0.71, 0.23), (0.34, 0.77), (0.93, 0.57)):      # off every edge and fold
                found = over(faces, (i + dx) / 2, (j + dz) / 2)
                assert len(found) == 1, (i, j, dx, dz, found)      # one face over every part of every cell: no hole, nothing twice
            high[i, j] = made_ground.surface(ZONE, TOPS)[i, j][0]
    # rock with one height all round stands half a course over it (the kerb); a tree stands on ground
    half = made_ground.surface(ZONE, TOPS)
    assert [half[0, 0], half[0, 1]] == [(1.31, 'lid'), (1.31, 'lid')] and at(faces, 3.25, 0.25) == [('grass', 0.81)]
    assert at(faces, 4.75, 1.25) == [('sand', 0.81)] and at(faces, 0.25, 3.25) == [('bed', -0.4)]
    assert high[4, 4] < high[4, 5] or high[4, 5] < high[4, 4]      # the stairs' two treads
    closed = set()
    for role, q in walls(faces):
        xs, ys, zs = zip(*q)
        key = ('x', max(xs), min(zs)) if max(xs) == min(xs) else ('z', max(zs), min(xs))
        closed.add((key, round(min(ys), 3), round(max(ys), 3)))
    asked = 0
    for (i, j), a in high.items():
        for (n, key) in (((i + 1, j), ('x', (i + 1) / 2, j / 2)), ((i, j + 1), ('z', (j + 1) / 2, i / 2))):
            b = high.get(n)
            up = (i, j) if b is None or a > b else n
            rock = ZONE['walls'][up[1] // 2][up[0] // 2] == 'r'      # a rock side leans: the cover seen from above holds it
            if b is not None and abs(a - b) > 1e-9 and min(a, b) > -0.4 and not rock and not {(i // 2, j // 2), (n[0] // 2, n[1] // 2)} & set(made_ground.flights(ZONE)):
                asked += 1
                assert (key, round(min(a, b), 3), round(max(a, b), 3)) in closed, (i, j, n, a, b)
    assert asked > 6


def test_a_wall_faces_the_lower_side_and_the_ground_faces_up():
    def normal(q):
        u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
        return u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]
    faces = made_ground.faces(ZONE, TOPS)
    assert all(normal(q)[1] > 0 for quads in faces.values() for q in quads if len({p[1] for p in q}) == 1)
    for role, q in walls(faces):
        if q[2] == q[3]:      # a closing triangle under a ledge
            continue
        n = normal(q)
        x, y, z = (sum(p[i] for p in q) / 4 for i in range(3))
        out = [0.1 * (1 if c > 1e-9 else -1 if c < -1e-9 else 0) for c in n]
        before = at(faces, x + out[0], z + out[2])
        assert not before or before[0][1] <= min(p[1] for p in q) + 1e-9, (role, q)


def test_a_ladder_cell_has_let_s_go_s_ladder_and_thin_ice_its_states(tmp_path, monkeypatch):
    import make_zone
    zone = dict(zone='z', kind='cave', cells=['...'], heights=[[0, 50, 0]], floor=['lon'], floor_kinds={'l': 'ladder', 'o': 'pit', 'n': 'thin_ice'})
    pieces = make_zone.Pieces('romfs', str(tmp_path), str(tmp_path))
    asked = []

    def ladder(donor):
        asked.append(donor)
        if donor != make_zone.LADDER_FROM:
            return None      # the kind's donor has none: Victory Road's
        pieces.low['pieces/ladder.glb'], pieces.size['pieces/ladder.glb'] = -1.0, (0.6, 0.4)
        return 'pieces/ladder.glb', {'pieces/ladder.png'}, 0.6, False
    monkeypatch.setattr(pieces, 'ladder', ladder)
    placed_, shown, files = make_zone.cell_things(zone, pieces)
    assert asked == ['r010d0101', 'r023d0101'] and placed_[0] == dict(model='pieces/ladder.glb', at=[0.5, 0.0, 0.2], turn=0, scale=[1, 1, 1])
    assert placed_[1]['at'] == [1.5, 0.5, 0.5] and placed_[0]['model'] != placed_[1]['model']
    assert [r['shown_when'] for r in shown] == [[dict(cell=[2, 0], ice=state)] for state in ('cracked', 'broken')]
    assert len({r['model'] for r in shown}) == 2 and {p['model'] for p in placed_ + shown} | {'pieces/ladder.png'} <= files


def test_a_walked_cell_walled_in_by_rock_is_rock():
    """FireRed lets some cells inside a cliff be walked though nothing comes to them: drawn as ground they were square pits."""
    zone = {'kind': 'route', 'cells': ['#####', '#.###', '#.###', '###.#', '###..'], 'walls': ['rrrrr', 'r rrr', 'r rrr', 'rrr r', 'rrr  '],
            'heights': [[31] * 5, [31, 31, 131, 31, 31], [31] * 5, [31] * 5, [31] * 5], 'doors': [], 'spots': []}
    got = made_ground.closed(zone)
    assert got['cells'][1:3] == ['#####', '#####'] and got['walls'][1:3] == ['rrrrr', 'rrrrr']
    assert got['heights'][1][1] == 131 and got['heights'][2][1] == 31      # as high as what is beside it
    assert got['cells'][3:] == ['###.#', '###..'] and zone['cells'][1] == '#.###'      # a walk to the zone's edge is a walk; the given zone stays
    for held in ({'spots': [{'cell': [1, 2]}]}, {'doors': [{'cells': [[1, 1]]}]}):
        assert made_ground.closed(dict(zone, **held))['cells'] == zone['cells']


def test_the_ground_raises_no_rock_under_a_building(monkeypatch):
    """A cave's arch stands over shut cells: their tops showed as a block of grass inside the arch."""
    import make_zone
    seen = []
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor: seen.append(shapes) or {})
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: ({}, set()))
    zone = {'kind': 'route', 'cells': ['###', '###', '#.#'], 'walls': ['rrr', 'rrr', 'r r'], 'heights': [[0] * 3] * 3, 'doors': [{'cells': [[1, 2]]}], 'spots': []}
    wear = {role: (None, None, 1.0) for role in ('ground', 'wall', 'lid')}
    make_zone.ground_of_place('', zone, {'ground': [(('donor',), wear)]}, under={(1, 1)})
    tops = {}
    for q in seen[0]['lid']:
        cell = int(min(p[0] for p in q)), int(min(p[2] for p in q))
        tops[cell] = max([tops.get(cell, 0)] + [p[1] for p in q])
    assert (1, 1) not in tops and tops[0, 0] == 0.5 and zone['cells'][1] == '###'


def test_rock_on_the_water_s_edge_slopes_down_to_its_bank_and_raises_no_block():
    """One Island's pier: a shut rock cell whose bank already stands a step above the water was raised a cell more, a tall plain brown block."""
    zone = dict(kind='town', cells=['...', '###', '~.~'], walls=['   ', 'rrr', '   '], heights=[[100, 100, 100], [100, 100, 100], [0, 100, 0]])
    assert max(h for h, _ in made_ground.surface(zone, {'r': 1.0}).values()) <= 1.0
    bank = dict(kind='town', cells=['~#.'], walls=[' r '], heights=[[0, 131, 131]])
    assert 0.31 < made_ground.surface(bank, {'r': 1.0})[2, 0][0] < 1.31


def test_the_sides_are_the_walls_the_ground_draws():
    zone = dict(kind='town', cells=['...', '#.#', '...'], walls=['   ', 't t', '   '], floor=['ggg', 'ggg', 'gkg'],
                floor_kinds={'g': 'grass', 'x': 'stairs', 'k': 'plank'}, heights=[[131] * 3, [131, 81, 131], [0, 31, 0]])
    listed = [(s['low'], s['high']) for s in made_ground.sides(zone, {'r': 1.0})]
    drawn = [(round(min(p[1] for p in q), 4), round(max(p[1] for p in q), 4)) for role, q in walls(made_ground.faces(zone, {'r': 1.0}))]
    assert sorted(listed) == sorted(drawn)


def test_a_waterfall_is_drawn_as_water_on_its_top_and_down_its_drop():
    zone = dict(kind='route', cells=['~', '.', '~'], walls=[' '] * 3, floor=['g', 'a', 'g'], floor_kinds={'g': 'grass', 'a': 'waterfall'},
                heights=[[300], [150], [0]])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert 'waterfall' in faces and 'ground' not in faces and 'grass' not in faces
    assert any(max(p[1] for p in q) - min(p[1] for p in q) > 0.3 for q in faces['waterfall']), 'the drop into the lower pool'


def _cave(*cells, **more):
    return dict(zone='z', kind='cave', width=len(cells[0]), height=len(cells), cells=list(cells), walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells], **more)


def test_a_cave_s_mass_rises_in_three_courses_from_the_walk():
    """D-1665: one course beside the walk, a second at three steps, the third from four on, as Let's Go builds it."""
    half = made_ground.surface(_cave('.######', '.######', '.######'), TOPS)
    assert [half[2 * x, 2][0] for x in range(1, 7)] == [1.0, 1.0, 2.0, 3.0, 3.0, 3.0]


def test_a_cave_s_top_is_carried_past_the_grid_and_a_town_s_is_not():
    cells = ('.######', '.######', '.######')
    got = made_ground.faces(_cave(*cells), TOPS)
    assert any(max(p[0] for p in q) > 7 and {p[1] for p in q} == {3.0} for q in got['lid'])
    assert not [q for q in got['wall'] if {p[0] for p in q} == {7}]
    assert min(p[0] for q in got['lid'] for p in q) >= 0      # nothing past the open edge cell
    town = made_ground.faces(dict(_cave(*cells), kind='town'), TOPS)
    assert max(p[0] for qs in town.values() for q in qs for p in q) == 7


def test_a_cave_s_wall_leans_back_half_a_cell():
    got = made_ground.faces(_cave('..', '##', '##', '##'), TOPS)
    across = [q for q in got['wall'] if 0 <= min(p[0] for p in q) < max(p[0] for p in q) <= 2]      # the faces along the side, in the grid
    slopes = [q for q in across if min(p[2] for p in q) == 1.0 and max(p[2] for p in q) == 1.5]
    assert slopes and all({(p[2], p[1]) for p in q} == {(1.0, 0.0), (1.5, 1.0)} for q in slopes)
    assert not [q for q in got['wall'] if {p[2] for p in q} == {1.0} and 0 <= min(p[0] for p in q) and max(p[0] for p in q) <= 2]


def test_a_cave_s_hips_and_ends_leave_no_gap():
    got = made_ground.faces(_cave('.##', '###', '###'), TOPS)
    edges = {}
    for quads in got.values():
        for q in quads:
            ring = [p for n, p in enumerate(q) if p != q[n - 1]]
            ring = [m for n, p in enumerate(ring) for r in [ring[(n + 1) % len(ring)]] for m in
                    ([p, tuple((a + b) / 2 for a, b in zip(p, r))] if max(abs(p[0] - r[0]), abs(p[2] - r[2])) > 0.75 else [p])]      # a whole cell's side is two halves
            for n, p in enumerate(ring):
                edge = frozenset((ring[n - 1], p))
                edges[edge] = edges.get(edge, 0) + 1
    inside = [e for e, n in edges.items() if all(0 < p[0] < 3 and 0 < p[2] < 3 for p in e) and n != 2]
    assert not inside, inside[:4]


def test_a_cave_s_ladder_cell_is_a_pit_one_cell_deep():
    zone = _cave('...', '...', floor=['glg', 'ggg'], floor_kinds={'g': 'ground', 'l': 'ladder'})
    got = made_ground.faces(zone, TOPS)
    floor = [q for q in got['pit'] if {p[1] for p in q} == {-1.0}]
    assert floor and min(p[0] for q in floor for p in q) == 1 and max(p[2] for q in floor for p in q) == 0.5
    sides = [q for q in got['pit'] if len({p[1] for p in q}) > 1]
    assert {(min(p[0] for p in q) == max(p[0] for p in q)) for q in sides} == {True, False} and len(sides) >= 4


def test_a_cave_s_flight_is_a_slope_of_the_floor_without_treads():
    zone = _cave('.', '.', '.', '.', heights=[[100], [75], [25], [0]], floor=['g', 'x', 'x', 'g'], floor_kinds={'g': 'ground', 'x': 'stairs'})
    got = made_ground.faces(zone, TOPS)
    assert 'nose' not in got and 'stairs' not in got and not [q for q in got['wall'] if len({p[2] for p in q}) == 1 and 0 < q[0][2] < 4]      # no riser
    assert {(p[2], p[1]) for q in got['cave'] for p in q} >= {(1.0, 1.0), (2.0, 0.5), (3.0, 0.0)}


def test_a_slope_s_picture_runs_along_the_side_it_looks_to():
    """A hip's first edge may run across its face: the picture was drawn out into one pale streak."""
    quad = [(1.0, 0.0, 0.0), (1.5, 1.0, 0.0), (1.5, 1.0, 0.5), (1.0, 0.0, 0.5)]      # looks west: the picture runs along z
    model = made_ground.model_of({'wall': [quad]}, {'wall': (0, None, 1.0)}, dict(textures=[], materials=[]))
    mesh = model['meshes'][0]
    us = [struct.unpack_from('<2f', mesh['data'], n * 32 + 24)[0] for n in range(4)]
    assert us == [0.0, 0.0, 0.5, 0.5]


def test_a_pier_that_runs_into_a_house_front_is_planked_to_it():
    """One Island: the harbour house's front, below a south door, lay as a strip of lawn with bushes across the pier."""
    zone = dict(zone='z', kind='town', cells=['~...~', '~###~'], walls=['     ', ' hhh '], heights=[[31] * 5, [31] * 5], floor=['gkkkg', 'ggggg'],
                floor_kinds={'g': 'grass', 'k': 'plank'})
    half = made_ground.surface(zone, TOPS)
    assert {half[2 * x, 2][1] for x in (1, 2, 3)} == {'plank'}
    assert made_ground.surface(dict(zone, floor=['ggggg'] * 2), TOPS)[4, 2][1] == 'grass'      # no pier: the ground as it was


def test_a_fall_is_a_slope_of_water_between_two_levels():
    zone = dict(kind='route', cells=['~', '.', '~'], walls=[' '] * 3, floor=['g', 'a', 'g'], floor_kinds={'g': 'grass', 'a': 'waterfall'},
                heights=[[300], [150], [0]])
    half = made_ground.surface(zone, {'r': 1.0})
    assert [half[0, 2], half[0, 3]] == [(2.25, 'waterfall'), (0.75, 'waterfall')]
    top = [q for q in made_ground.faces(zone, {'r': 1.0})['waterfall'] if len({p[1] for p in q}) == 2 and len({p[2] for p in q}) == 2]
    assert {p[1] for q in top for p in q} == {3.0, 1.5, 0.0}      # one slope, the upper water's edge to the lower's
    assert not made_ground.flights(zone), 'no stone stair is laid on a fall'


def test_the_ground_reaches_the_water_wall():
    zone = dict(kind='route', cells=['~.'], walls=['  '], floor=['gg'], floor_kinds={'g': 'grass'}, heights=[[0, 31]])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert min(p[0] for q in faces['grass'] for p in q) == 0.8, 'the lawn runs out to the wall'
    assert {p[0] for q in faces['shore'] for p in q} == {0.8}
    assert max(p[0] for q in faces['bed'] for p in q) == 0.8
    assert max(p[0] for q in made_ground.faces(dict(zone, kind='cave'), {'r': 1.0})['bed'] for p in q) == 1.0
    tall = made_ground.faces(dict(zone, heights=[[0, 131]]), {'r': 1.0})      # higher than its bank: a ledge on the wall's top
    ledge = [q for role in tall for q in tall[role] if {p[1] for p in q} == {0.31} and min(p[0] for p in q) == 0.8]
    assert ledge and max(p[0] for q in ledge for p in q) == 1.0, tall


def a_profile(high=1.0, backs=(0.0, 0.05, 0.11, 0.37, 0.41, 0.5), ups=(0.0, 0.17, 0.39, 0.63, 0.88, 1.0)):
    return dict(high=high, rate=0.5, rows=[dict(up=u, back=b * high, up_value=u * high, fringe=None if 0.3 < u < 0.5 else (0.5, 0.9), colour=(255, 255, 255, 255))
                                           for u, b in zip(ups, backs)])


HALF_ROWS = (0.5, (0.0, 0.1, 0.2, 0.25), (0.0, 0.34, 0.7, 1.0))


def rows_of(bands):
    """{(x, y, z)} of every point of banded()'s bands."""
    return {tuple(round(c, 4) for c in p) for band in bands for p in band['points']}


def test_a_side_s_rows_stand_at_the_course_s_heights_and_backs():
    # a side along x, foot on z = 2, its top 0.5 back (towards -z)
    left, right = [(0, 0.0, 2.0), (0, 1.0, 1.5)], [(1, 0.0, 2.0), (1, 1.0, 1.5)]
    bands = made_ground.banded(left, right, [a_profile()])
    assert len(bands) == 5 and [b['band'] for b in bands] == [0, 1, 2, 3, 4]
    at = {p[1]: p[2] for p in rows_of(bands)}
    assert at[0.63] == 1.63 and at[0.17] == 1.95 and at[1.0] == 1.5


def test_two_sides_at_a_hip_share_every_row_point():
    one = made_ground.banded([(0, 0.0, 2.0), (0, 1.0, 1.5)], [(2, 0.0, 2.0), (1.5, 1.0, 1.5)], [a_profile()])
    other = made_ground.banded([(2, 0.0, 2.0), (1.5, 1.0, 1.5)], [(2, 0.0, 0.0), (1.5, 1.0, 0.0)], [a_profile()])
    edge = lambda bands, a, b: sorted(p for p in rows_of(bands) if abs((p[0] - 2) - (p[2] - 2)) < 1e-3)
    assert edge(one, 0, 0) == edge(other, 0, 0) and len(edge(one, 0, 0)) == 6


def test_two_sides_in_a_valley_share_every_row_point():
    one = made_ground.banded([(0, 0.0, 2.0), (0, 1.0, 1.5)], [(2, 0.0, 2.0), (2.5, 1.0, 1.5)], [a_profile()])
    other = made_ground.banded([(2, 0.0, 2.0), (2.5, 1.0, 1.5)], [(2, 0.0, 4.0), (2.5, 1.0, 4.0)], [a_profile()])
    edge = lambda bands: sorted(p for p in rows_of(bands) if abs((p[0] - 2) + (p[2] - 2)) < 1e-3)
    assert edge(one) == edge(other) and len(edge(one)) == 6


def test_a_side_beside_a_slope_follows_its_foot():
    bands = made_ground.banded([(0, 0.5, 2.0), (0, 1.5, 1.5)], [(1, 0.0, 2.0), (1, 1.5, 1.5)], [a_profile()])
    ends = {p[0]: [] for p in rows_of(bands)}
    for p in rows_of(bands):
        ends[p[0]].append(p[1])
    assert min(ends[0]) == 0.5 and min(ends[1]) == 0.0 and max(ends[0]) == max(ends[1]) == 1.5


def test_a_side_and_a_half_is_a_whole_course_under_a_half_course():
    half = a_profile(*HALF_ROWS)
    assert made_ground.stack(1.5, a_profile(), half) == [a_profile(), half]
    assert made_ground.stack(2.0, a_profile(), half) == [a_profile(), a_profile()]
    assert made_ground.stack(0.31, a_profile(), half) == [half]
    assert made_ground.stack(1.1, a_profile(), half) == [a_profile()]
    bands = made_ground.banded([(0, 0.0, 2.0), (0, 1.5, 1.25)], [(1, 0.0, 2.0), (1, 1.5, 1.25)], made_ground.stack(1.5, a_profile(), half))
    at = {p[1]: p[2] for p in rows_of(bands)}
    assert len(bands) == 8 and at[1.0] == 1.5 and at[1.5] == 1.25


def test_a_course_face_is_written_with_the_donor_s_coordinates_and_colours():
    profile = a_profile()
    rows = profile['rows']
    rows[0]['colour'], rows[0]['fringe'] = (46, 123, 110, 255), (0.5, 0.95)
    side = ([(0, 0.0, 2.0), (0, 1.0, 1.5)], [(4, 0.0, 2.0), (4, 1.0, 1.5)])
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    got = made_ground.model_of({'course_grass': [side]}, {'course_grass': (None, dict(whole=dict(profile, material=0), half=None), 1.0)}, donor)
    mesh = got['meshes'][0]
    assert [(a['type'], a['count']) for a in mesh['attrs']] == [(0, 3), (1, 3), (3, 2), (4, 2), (5, 2), (7, 4)]
    points = list(struct.iter_unpack('<12f4B', mesh['data']))
    foot = [p for p in points if p[1] == 0.0]
    assert len(foot) == 2 and all(abs(p[9]) < 1e-6 and abs(p[11] - 0.95) < 1e-6 and p[12:] == (46, 123, 110, 255) for p in foot)
    far = next(p for p in foot if p[0] == 400.0)
    assert abs(far[8] - 2.0) < 1e-6 and abs(far[10] - 2.0) < 1e-6      # along the run: half a cell's picture a cell
    assert abs(far[6] - 4 / 3) < 1e-6 and abs(far[7] + 2 / 3) < 1e-6      # by place, a third of a cell
    middle = [p for p in points if abs(p[1] - 39.0) < 1e-3]
    assert middle and all(abs(p[10] + 0.05) < 1e-6 and p[12:] == (255,) * 4 for p in middle)
    assert all(p[5] > 0 for p in points)      # the front looks at the low side
    assert got['meshes'][0]['polys'][0]['material'] == 0


def test_an_open_air_side_is_courses_and_a_cave_s_is_a_wall():
    rows = ['rr..', '.~..', '....']
    zone = dict(kind='route', zone='t', cells=['##..', '.~..', '....'], walls=['rr..', '....', '....'], heights=[[0] * 4] * 3,
                floor=['....'] * 3, floor_kinds={}, entrances=[])
    shapes = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
    assert all(q[0][0] <= 0 or q[0][2] <= 0 for q in shapes['wall'])      # only the sides past the zone's edge stay walls
    assert shapes['course_grass'] and shapes['bank_grass']
    assert all(set(side) == {'slope', 'foot', 'high', 'along'} for side in shapes['course_grass'])      # rock nobody walks is a face
    assert all(line[-1][1] <= 0.31 + 1e-6 for side in shapes['bank_grass'] for line in side)      # the water's face stops at the ledge
    plain = made_ground.faces(zone, {'r': 1.0})
    assert 'wall' in plain and not any(role.startswith(('course_', 'bank_')) for role in plain)
    cave = made_ground.faces(dict(zone, kind='cave'), {'r': 1.0}, lambda role: 'grass')
    assert 'wall' in cave and not any(role.startswith(('course_', 'bank_')) for role in cave)


def test_a_side_passes_through_every_point_of_its_upright_line():
    """Three heights meet at one corner: the line there bends. A course that went straight past the bend left a wedge of sky."""
    bent = [(0, 0.0, 2.0), (-0.4, 0.75, 1.6), (0.5, 1.0, 1.5)]
    bands = made_ground.banded(bent, [(1, 0.0, 2.0), (1, 1.0, 1.5)], [a_profile()], straight=(True, False))
    points = rows_of(bands)
    assert {(-0.4, 0.75, 1.6), (0.0, 0.0, 2.0), (0.5, 1.0, 1.5)} <= points
    for x, y, z in points:
        if x < 0.75:      # on the bent line, not beside it
            a, b = (bent[0], bent[1]) if y <= 0.75 else (bent[1], bent[2])
            t = (y - a[1]) / (b[1] - a[1])
            assert abs(x - (a[0] + (b[0] - a[0]) * t)) < 1e-3 and abs(z - (a[2] + (b[2] - a[2]) * t)) < 1e-3, (x, y, z)


def test_only_a_line_that_two_sides_share_whole_takes_the_course_s_shape():
    run = [([(n, 0.0, 2.0), (n, 1.0, 1.5)], [(n + 1, 0.0, 2.0), (n + 1, 1.0, 1.5)]) for n in (0, 1)]
    short = ([(2, 0.5, 1.75), (2, 1.0, 1.5)], [(3, 0.5, 1.75), (3, 1.0, 1.5)])
    assert made_ground.shared_whole(run) == {tuple(run[0][1])}
    assert made_ground.shared_whole(run + [short]) == {tuple(run[0][1])}
    assert made_ground.shared_whole([run[0], (run[0][1], [(2, 0.0, 2.0), (2, 1.0, 1.5)]), (run[0][1], [(1, 0.5, 0.0), (1, 1.0, 0.0)])]) == {tuple(run[0][1])}
    assert made_ground.shared_whole(run[:1] + [(short[0], [(1, 0.0, 2.0), (1, 0.5, 1.75)])]) == set()


def test_a_wall_s_rows_stand_upright_whatever_its_donor_s_hair_of_a_lean():
    wall = a_profile(backs=(0.0, 0.009, -0.003), ups=(0.0, 0.15, 1.0))
    bands = made_ground.banded([(0, 0.0, 2.0), (0, 1.0, 1.5)], [(1, 0.0, 2.0), (1, 1.0, 1.5)], [wall])
    assert {p[2] for p in rows_of(bands) if p[1] == 0.15} == {1.925}


def rock_zone(cells, heights, tops=None):
    return dict(kind='route', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells],
                tops=tops or [' ' * len(row) for row in cells], floor=[''.join('g' for c in row) for row in cells], floor_kinds={'g': 'grass'}, heights=heights)


def test_touching_top_cells_stand_at_one_height_a_course_over_the_highest_walk():
    zone = rock_zone(['.##.'], [[31, 31, 131, 131]], [' TT '])
    tops, field = made_ground.rock_field(zone)
    assert tops == {(1, 0): 2.31, (2, 0): 2.31} and not field
    assert [made_ground.surface(zone, {'r': 1.0})[i, 0][0] for i in range(2, 6)] == [2.31] * 4


def corner_heights(zone, vj=0):
    _, field = made_ground.rock_field(zone)
    at = {}
    for (i, j), (four, _, _) in field.items():
        for v, h in zip(((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)), four):
            at[v] = h
    return [at[v, vj] for v in sorted({v for v, _ in at})]


def test_a_face_four_cells_wide_is_one_straight_slope():
    zone = rock_zone(['.####~'], [[131, 131, 131, 131, 131, 0]])
    got = corner_heights(zone)
    assert got[0] == 1.31 and got[-1] == 0.31 and len(got) == 9
    assert all(abs((a - b) - 0.125) < 1e-3 for a, b in zip(got, got[1:])), got


def test_a_face_between_a_walk_and_a_top_has_no_level_part():
    zone = rock_zone(['.##T'.replace('T', '#')], [[31, 31, 31, 31]], ['   T'])
    got = corner_heights(zone)
    assert got[0] == 0.31 and got[-1] == 1.31 and all(a < b for a, b in zip(got, got[1:])), got


def test_a_lump_with_one_height_all_round_stands_half_a_course():
    zone = rock_zone(['.#.'], [[31, 31, 31]])
    assert set(corner_heights(zone)) == {0.81}


def test_a_face_s_quarters_leave_no_gap_and_no_side_between_them():
    zone = rock_zone(['.###~'], [[131, 131, 131, 131, 0]])
    faces = made_ground.faces(zone, {'r': 1.0})
    slope = [q for q in faces['wall'] if min(p[0] for p in q) >= 1.0 and max(p[0] for p in q) <= 4.0 and len({p[1] for p in q}) > 1]
    assert not [q for role in faces for q in faces[role] if role == 'wall' and len({p[0] for p in q}) == 1 and 1.0 < q[0][0] < 4.0], 'a side inside the face'
    assert {p[0] for q in slope for p in q} >= {1.0, 1.5, 2.0, 2.5, 3.0, 3.5}
    assert not [s for s in made_ground.sides(zone, {'r': 1.0}) if s['low_role'] != 'out']


def test_a_face_is_cut_along_the_level_at_the_course_s_rows():
    triangle = ((0.0, 0.0, 0.0), (1.0, 1.0, 0.0), (0.0, 1.0, 1.0))
    got = made_ground.levelled(triangle, [0.0, 0.25, 0.5, 1.0])
    assert [k for k, _ in got] == [0, 1, 2]
    for k, poly in got:
        low, high = [0.0, 0.25, 0.5, 1.0][k:k + 2]
        assert all(low - 1e-6 <= p[1] <= high + 1e-6 for p in poly)


def fringed(high):
    rows = [dict(up=u, back=0.0, up_value=u * high, fringe=(0.5, 0.9) if u in (0.0, 0.2, 0.8, 1.0) else None, colour=(9, 9, 9, 255) if u in (0.0, 0.2, 0.8, 1.0) else (1, 1, 1, 255))
            for u in (0.0, 0.2, 0.4, 0.6, 0.8, 1.0)]
    return dict(high=high, rate=0.5, rows=rows, material=0)


def test_only_the_lowest_foot_has_a_fringe_and_only_the_highest_top_a_lip():
    slope = dict(slope=((0.0, 0.0, 0.0), (0.0, 2.0, -1.0), (1.0, 2.0, -1.0)), foot=0.0, high=2.0)
    pieces = made_ground.slope_pieces(slope, dict(whole=fringed(1.0), half=fringed(0.5)))
    worn = [(min(p[1] for p in q), max(p[1] for p in q)) for q, values, _ in pieces if all(v[1] for v in values)]
    assert worn and all(high <= 0.2 + 1e-4 or low >= 1.8 - 1e-4 for low, high in worn), worn


def test_a_levelled_face_carries_the_course_s_rows_by_height():
    side = dict(slope=((0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (1.0, 1.0, -1.0)), foot=0.0, high=1.0)
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    got = made_ground.model_of({'course_grass': [side]}, {'course_grass': (None, dict(whole=fringed(1.0), half=None), 1.0)}, donor)
    points = list(struct.iter_unpack('<12f4B', got['meshes'][0]['data']))
    assert points and all(abs(p[9] - p[1] / 100) < 1e-4 for p in points), 'the second set is the height within the course'
    assert got['meshes'][0]['polys'][0]['faces']


def test_a_mass_s_top_wears_bare_rock_not_lawn():
    zone = rock_zone(['.##'], [[31, 31, 31]], [' TT'])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert faces['rock'] and {p[1] for q in faces['rock'] for p in q} == {1.31}
    assert all(max(p[0] for p in q) <= 1.0 for q in faces['grass'])


def test_past_an_edge_the_top_goes_on_at_its_height():
    import make_zone
    zone = dict(rock_zone(['.##'], [[31, 31, 31]], [' TT']), width=3, height=1, border='rrrr', zone='t')
    seen = []
    keep = make_zone.dressed
    make_zone.dressed = lambda ring, dress: seen.append(ring) or []
    try:
        make_zone.bordered(zone, 'tile', {}, {})
    finally:
        make_zone.dressed = keep
    assert seen[0]['heights'][make_zone.skirt.BORDER_REACH][make_zone.skirt.BORDER_REACH + 3] == 31


def test_a_face_wears_the_bare_row_in_a_grassy_place_too():
    """Cape Brink: a wide face is gentle, and Let's Go's grass cliff lays lawn on what looks up: the rock drew green."""
    zone = rock_zone(['.####~'], [[131, 131, 131, 131, 131, 0]])
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare' if role == 'rock' else 'grass')
    assert faces['course_bare'] and not [s for s in faces.get('course_grass', []) if isinstance(s, dict)]


def test_every_corner_of_a_face_wears_the_side_picture_whatever_its_tilt():
    """The game reads the side set where a triangle is steeper than a line (0.6) and set 0 elsewhere: a face near that line drew smooth soil with
    dark shards in it."""
    zone = rock_zone(['.##~', '.##~'], [[131, 131, 131, 0]] * 2)
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare')
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    got = made_ground.model_of({'course_bare': faces['course_bare']}, {'course_bare': (None, dict(whole=fringed(1.0), half=fringed(0.5)), 1.0)}, donor)
    points = list(struct.iter_unpack('<12f4B', got['meshes'][0]['data']))
    assert points and all(abs(p[6] - p[8]) < 1e-5 and abs(p[7] - (1 - p[9])) < 1e-5 for p in points)
    by_cell = {}
    for side in faces['course_bare']:
        cell = tuple(int(sum(p[i] for p in side['slope']) / 3) for i in (0, 2))
        by_cell.setdefault(cell, set()).add(side['along'])
    assert all(len(v) == 1 for v in by_cell.values()), 'one way along for a whole cell'
