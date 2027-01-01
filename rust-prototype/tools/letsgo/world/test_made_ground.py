"""The made ground of an added place (made_ground.py), on a made-up place: a mesa of rock, a raised floor behind a ledge, rock stairs and a pond."""
import itertools
import json
import math
import os
import random
import struct
import sys

import made_ground
import made_land
import made_water
import make_zone

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import gf2glb  # noqa: E402
import pytest  # noqa: E402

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

    def ladder(donor, down=False):
        asked.append((donor, down))
        if donor != make_zone.LADDER_DOWN_FROM:
            return None
        pieces.low['pieces/ladder.glb'], pieces.size['pieces/ladder.glb'] = -1.0, (0.6, 0.4)
        return 'pieces/ladder.glb', {'pieces/ladder.png'}, 0.6, False
    monkeypatch.setattr(pieces, 'ladder', ladder)
    placed_, shown, files = make_zone.cell_things(zone, pieces)
    assert asked == [(make_zone.LADDER_DOWN_FROM, True)] and placed_[0] == dict(model='pieces/ladder.glb', at=[0.5, 0.0, 0.2], turn=0, scale=[1, 1, 1])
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
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): seen.append(shapes) or {})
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
    assert made_ground.surface(bank, {'r': 1.0})[2, 0] == (1.31, 'grass')      # flat on the walk it leads up to


def test_the_sides_are_the_walls_the_ground_draws():
    zone = dict(kind='town', cells=['...', '#.#', '...'], walls=['   ', 't t', '   '], floor=['ggg', 'ggg', 'gkg'],
                floor_kinds={'g': 'grass', 'x': 'stairs', 'k': 'plank'}, heights=[[131] * 3, [131, 81, 131], [0, 31, 0]])
    listed = {(s['low'], s['high']) for s in made_ground.sides(zone, {'r': 1.0})}
    faces = made_ground.faces(zone, {'r': 1.0})
    drawn = {(round(min(p[1] for p in q), 4), round(max(p[1] for p in q), 4)) for role, q in walls(faces)}
    assert listed <= drawn, listed - drawn
    assert not holes(zone, (0.26, 0.26, 2.74, 2.74))


def test_a_waterfall_is_drawn_as_water_on_its_top_and_down_its_drop():
    zone = dict(kind='route', cells=['~', '.', '~'], walls=[' '] * 3, floor=['g', 'a', 'g'], floor_kinds={'g': 'grass', 'a': 'waterfall'},
                heights=[[300], [150], [0]])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert 'waterfall' in faces and 'ground' not in faces and 'grass' not in faces
    assert any(max(p[1] for p in q) - min(p[1] for p in q) > 0.3 for q in faces['waterfall']), 'the drop into the lower pool'


def _cave(*cells, **more):
    return dict(zone='z', kind='cave', width=len(cells[0]), height=len(cells), cells=list(cells), walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells], **more)


def test_no_rock_stands_over_a_hole_in_the_floor():
    """BUG-5e1a7c14: Dotted Hole B1F's south rock stood as a wedge over the hole FireRed draws at its foot: the hole's cell did not bring
    the mass down, so its foot kept a point a course high over the hole's south edge."""
    zone = _cave('...', '###', floor=['coc', '   '], floor_kinds={'c': 'cave', 'o': 'pit'})
    faces = made_ground.faces(zone, {'r': 1.0})
    foot = [p[1] for qs in faces.values() for q in qs for p in q if p[2] == 1 and 1 <= p[0] <= 2]
    assert foot and max(foot) == 0, max(foot)


def test_the_wall_behind_a_hole_at_its_foot_is_whole():
    """BUG-5e1a7c14: a hole in Dotted Hole's floor is a door too, and the north wall stood upright beside it as beside a mouth: the point
    over the hole's edge stayed a course high between two faces at the floor, a wedge with a dark spike in it."""
    hole = dict(floor=['   ', 'coc'], floor_kinds={'c': 'cave', 'o': 'pit'})
    door = [{'id': 'z:door:0', 'cells': [[1, 1]]}]
    plain = made_ground.faces(_cave('###', '...', **hole), {'r': 1.0})
    with_door = made_ground.faces(_cave('###', '...', doors=door, **hole), {'r': 1.0})
    assert with_door == plain


def test_a_cave_s_top_is_carried_past_the_grid_and_a_town_s_is_not():
    cells = ('.######', '.######', '.######')
    got = made_ground.faces(_cave(*cells), TOPS)
    assert any(max(p[0] for p in q) > 7 and {p[1] for p in q} == {3.0} for q in got['lid'])
    assert not [q for q in got['wall'] if {p[0] for p in q} == {7}]
    assert min(p[0] for q in got['lid'] for p in q) >= 0      # nothing past the open edge cell
    town = made_ground.faces(dict(_cave(*cells), kind='town'), TOPS)
    assert max(p[0] for qs in town.values() for q in qs for p in q) == 7


def test_a_cave_s_rock_is_carried_as_far_south_as_north():
    cave = _cave('###', '#.#', '###')
    got = made_ground.carried(cave)
    assert (1, 2 + 22) in got and (1, -22) in got and (-22, 2 + 22) in got
    assert (1, 3 + 22) not in got and (1, -23) not in got


def test_south_of_a_summit_s_floor_the_mountain_s_flank_falls_away():
    """BUG-5e1a7bdb: Navel Rock's summit is a cave under the open sky; its mass stood south of the floor and cut RED off at the waist."""
    cells = ('#######', '##...##', '##...##', '#######', '#######', '#######')
    half = made_ground.surface(_cave(*cells, sky=True), TOPS)
    assert all(h < 0 for (i, j), (h, _) in half.items() if j >= 6), 'every half cell south of the floor lies under it'
    assert half[6, 10][0] < half[6, 6][0], 'and lower the farther south'
    assert half[0, 2][0] > 0 and half[6, 0][0] > 0, 'beside the floor and north of it the rock stands as before'
    roofed = made_ground.surface(_cave(*cells), TOPS)
    assert min(h for h, _ in roofed.values()) >= 0, "a cave under rock keeps its mass"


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


def test_a_level_corner_piece_with_three_corners_in_line_still_looks_up():
    """Ruin Valley's notch (BUG-5e1a7b8c): the top beside a corner is a level quad whose first three corners lie in one line. The normal of
    those three was nothing, the piece writer took the corner for a wall and gave it one pale texel of the wall picture."""
    quad = [(1.5, 1.0, 0.75), (1.5, 1.0, 1.0), (1.5, 1.0, 0.5), (1.0, 1.0, 0.5)]
    mesh = made_ground.model_of({'wall': [quad]}, {'wall': (0, None, 1.0)}, dict(textures=[], materials=[]))['meshes'][0]
    assert [struct.unpack_from('<3f', mesh['data'], n * 32 + 12) for n in range(4)] == [(0.0, 1.0, 0.0)] * 4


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
    bed = made_ground.BED      # the fall's ground is a bed under the water's line, as a pool's
    assert [half[0, 2], half[0, 3]] == [(round(2.25 - bed, 4), 'waterfall'), (round(0.75 - bed, 4), 'waterfall')]
    top = [q for q in made_ground.faces(zone, {'r': 1.0})['waterfall'] if len({p[1] for p in q}) == 2 and len({p[2] for p in q}) == 2]
    assert {p[1] for q in top for p in q} == {round(h - bed, 4) for h in (3.0, 1.5, 0.0)}      # one slope, under the water's
    assert not made_ground.flights(zone), 'no stone stair is laid on a fall'


def test_the_ground_reaches_the_water_wall():
    zone = dict(kind='route', cells=['~.'], walls=['  '], floor=['gg'], floor_kinds={'g': 'grass'}, heights=[[0, 31]])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert min(p[0] for q in faces['grass'] for p in q) == 0.8, 'the lawn runs out to the wall'
    assert {p[0] for q in faces['shore'] for p in q} == {0.8}
    assert max(p[0] for q in faces['bed'] for p in q) == 0.8
    assert max(p[0] for q in made_ground.faces(dict(zone, kind='cave'), {'r': 1.0})['bed'] for p in q) == 1.0
    tall = made_ground.faces(dict(zone, heights=[[0, 71]]), {'r': 1.0})      # a ledge above its bank, no cliff: on the wall's top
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


def test_a_cave_s_mass_is_not_brought_down_where_a_floor_at_its_own_height_ends():
    """Seafoam B4F: the rock at an opening's side came down to the lower floor, and the ledge floor's corner stood over it as a white point."""
    zone = _cave('....', '....', '....', '..##', '....', heights=[[100] * 4, [100] * 4, [75, 75, 100, 100], [25, 25, 0, 0], [0] * 4],
                 floor=['gggg'] * 5, floor_kinds={'g': 'ground'})
    got = made_ground.faces(zone, TOPS)
    # the mass's own face starts at the floor's corner and runs south of it
    assert any((2.0, 1.0, 3.0) in q and max(p[2] for p in q) > 3 for role, quads in got.items() if role != 'lid' for q in quads)


def test_a_crest_that_faces_north_lays_the_cliff_s_lip_on_the_land():
    """Sevault Canyon: the camera looks north, so a north face is never seen and its crest was a bare edge; Let's Go's own lip strip shows there."""
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    wear = {'course_grass': (None, dict(whole=dict(a_profile(), material=0), half=None), 1.0)}
    north = ([(1, 0.0, 2.0), (1, 1.0, 2.0)], [(0, 0.0, 2.0), (0, 1.0, 2.0)])
    south = ([(0, 0.0, 4.0), (0, 1.0, 4.0)], [(1, 0.0, 4.0), (1, 1.0, 4.0)])

    def points(side):
        mesh = made_ground.model_of({'course_grass': [side]}, wear, donor)['meshes'][0]
        return [(p[0] / 100, p[1] / 100, p[2] / 100) for p in struct.iter_unpack('<12f4B', mesh['data'])]
    out = [p for p in points(north) if p[2] < 1.95]      # north of the crest's line, over the low side
    assert out and all(p[1] > 0.95 for p in out) and min(p[2] for p in out) >= 1.83, 'the lip, lying out from the crest'
    mesh = made_ground.model_of({'course_grass': [north]}, wear, donor)['meshes'][0]
    at = points(north)
    for poly in mesh['polys']:
        for n in range(0, len(poly['faces']), 3):
            a, b, c = (at[k] for k in poly['faces'][n:n + 3])
            if min(a[2], b[2], c[2]) < 1.95:      # a triangle of the laid lip: its front looks up
                u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
                assert u[2] * v[0] - u[0] * v[2] >= 0
    assert not [p for p in points(south) if abs(p[2] - 4.0) > 0.01], 'a face the camera sees keeps its own lip'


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


def test_a_side_that_is_no_count_of_half_courses_has_its_lowest_course_cut_by_the_ground():
    """BUG-5e1a7bc1: FOUR ISLAND's spike, a side of 0.75 that wore a half course drawn out to one and a half of its size."""
    whole, half = a_profile(), a_profile(*HALF_ROWS)
    donors = [whole, half]
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    profiles = dict(whole=dict(whole, material=0), half=dict(half, material=0))
    for high in (0.25, 0.75, 0.81, 1.25, 1.75, 2.25):
        made = made_ground.courses_for(high, whole, half)
        assert abs(sum(c['high'] for c in made) - high) < 1e-3, (high, made)
        assert all(c in donors for c in made[1:]), 'every course but the lowest is the donor\'s own'
        cut = made[0]
        assert cut not in donors and (cut['high'] > 0.5 or high < 0.5), (high, cut['high'])
    for high in (0.5, 1.0, 1.5, 2.0, 1.1):
        assert made_ground.courses_for(high, whole, half) == made_ground.stack(high, whole, half), high
    assert made_ground.courses_for(0.75, whole, None) == made_ground.stack(0.75, whole, None)
    def tallest(high):
        side = ([(0, 0.0, 2.0), (0, high, 1.5)], [(1, 0.0, 2.0), (1, high, 1.5)])
        got = made_ground.model_of({'course_grass': [side]}, {'course_grass': (None, profiles, 1.0)}, donor)
        return max(p[1] for p in struct.iter_unpack('<12f4B', got['meshes'][0]['data']))
    cell = tallest(1.0)
    for high in (0.25, 0.75, 0.81, 1.25, 1.75, 2.25):
        side = ([(0, 0.0, 2.0), (0, high, 1.5)], [(1, 0.0, 2.0), (1, high, 1.5)])
        bands = made_ground.banded(*side, made_ground.courses_for(high, whole, half))
        assert max(p[1] for p in rows_of(bands)) == high
        assert abs(tallest(high) - high * cell) < 0.1, high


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
    zone = dict(kind='route', zone='t', cells=['##..', '.~..', '....'], walls=['rr..', '....', '....'], heights=[[0] * 4] * 3, tops=['TT  ', '    ', '    '],
                floor=['....'] * 3, floor_kinds={}, entrances=[])
    shapes = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
    assert all(q[0][0] <= 0 or q[0][2] <= 0 for q in shapes['wall'])      # only the sides past the zone's edge stay walls
    assert shapes['course_grass'] and shapes['bank_grass']
    assert not [s for s in shapes['course_grass'] if isinstance(s, dict)]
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


def test_a_face_cell_beside_a_top_stands_at_the_top():
    zone = rock_zone(['.##'], [[181, 181, 181]], ['  T'])
    tops, faces = made_ground.rock_field(zone)
    assert tops == {(2, 0): 2.81} and faces == {(1, 0): (2.81, 'rock')}


def test_a_band_of_faces_from_a_walk_to_the_sea_is_flat_at_the_walk():
    zone = rock_zone(['.####~'], [[131, 131, 131, 131, 131, 0]])
    _, faces = made_ground.rock_field(zone)
    assert faces == {(x, 0): (1.31, 'grass') for x in range(1, 5)}


def test_faces_between_two_walks_split_at_the_middle_the_higher_on_a_tie():
    # FireRed draws the cliff's side tile on both of two cells between two walks (Ruin Valley (35..36, 11..17)): both are the higher one's, and
    # the cliff's foot stands on the low walk's line (design 6 split them at the middle, FireRed naming no height for them)
    _, faces = made_ground.rock_field(rock_zone(['.##.'], [[181, 181, 81, 81]]))
    assert [faces[1, 0][0], faces[2, 0][0]] == [1.81, 1.81] and faces[2, 0][1] == 'rock'
    _, faces = made_ground.rock_field(rock_zone(['.#.'], [[181, 181, 81]]))
    assert faces[1, 0][0] == 1.81


def test_a_lump_with_one_height_all_round_stands_half_a_course():
    _, faces = made_ground.rock_field(rock_zone(['.#.'], [[31, 31, 31]]))
    assert faces == {(1, 0): (0.81, 'lid')}


def test_a_face_cell_is_level():
    zone = rock_zone(['.###~'], [[131, 131, 131, 131, 0]])
    half = made_ground.surface(zone, {'r': 1.0})
    assert {half[i, j] for i in range(2, 8) for j in (0, 1)} == {(1.31, 'grass')}


def test_every_change_of_height_in_rock_is_a_side_on_one_line():
    zone = rock_zone(['.##'], [[181, 181, 181]], ['  T'])
    sides = [s for s in made_ground.sides(zone, {'r': 1.0}) if s['low_role'] != 'out' and s['turn'] == 270]
    assert {(s['line'], s['low'], s['high'], s['lean']) for s in sides} == {(1.0, 1.81, 2.81, 0.5)}
    faces = made_ground.faces(zone, {'r': 1.0})
    assert {p[1] for role, quads in faces.items() if role != 'wall' for q in quads for p in q if 1.0 <= p[0] <= 3.0} >= {2.81}
    assert all(len({p[1] for p in q}) == 1 for q in faces['rock']), 'nothing sloped behind it'


def test_no_side_s_top_lies_more_than_half_its_height_behind_its_foot():
    zone = rock_zone(['.#.#.#'], [[0, 0, 50, 0, 150, 0]], [' T T T'])
    seen = {round(s['high'] - s['low'], 2): s['lean'] for s in made_ground.sides(zone, {'r': 1.0}) if s['low_role'] != 'out'}
    assert seen and all(lean <= min(height / 2, 0.5) + 1e-6 for height, lean in seen.items()), seen


def fringed(high):
    rows = [dict(up=u, back=0.0, up_value=u * high, fringe=(0.5, 0.9) if u in (0.0, 0.2, 0.8, 1.0) else None, colour=(9, 9, 9, 255) if u in (0.0, 0.2, 0.8, 1.0) else (1, 1, 1, 255))
            for u in (0.0, 0.2, 0.4, 0.6, 0.8, 1.0)]
    return dict(high=high, rate=0.5, rows=rows, material=0)


def model_points(shapes, profiles):
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    got = made_ground.model_of(shapes, {role: (None, profiles, 1.0) for role in shapes}, donor)
    return [p for mesh in got['meshes'] for p in struct.iter_unpack('<12f4B', mesh['data'])]


def test_no_stored_normal_of_a_course_face_is_flatter_than_the_material_s_line():
    for high in (100, 50):
        zone = rock_zone(['.##'], [[0, 0, 0]], [' TT'] if high == 100 else None)
        faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare')
        courses = {role: faces[role] for role in faces if role.startswith('course_')}
        points = model_points(courses, dict(whole=dict(a_profile(), material=0), half=dict(a_profile(*HALF_ROWS), material=0)))
        assert points and max(abs(p[4]) for p in points) < 0.6, high


def lawns_beside_one_patch():
    zone = rock_zone(['.#.', '.#.', '.#.'], [[31, 31, 31], [131, 131, 131], [181, 181, 181]])
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
    return {role: faces[role] for role in faces if role.startswith('course_')}


def test_a_lawn_above_a_side_has_the_lip_along_its_whole_edge():
    profiles = dict(whole=fringed(1.0), half=fringed(0.5))
    sides = [s for s in lawns_beside_one_patch()['course_grass'] if s[0][-1][1] - s[0][0][1] > 0.4]
    assert sides
    for side in sides:
        points = model_points({'course_grass': [side]}, profiles)
        top = max(p[1] for p in points)
        assert all(p[10] != -0.05 for p in points if abs(p[1] - top) < 1e-3), side


def test_a_lawn_at_a_side_s_foot_has_the_fringe():
    profiles = dict(whole=fringed(1.0), half=fringed(0.5))
    sides = [s for s in lawns_beside_one_patch()['course_grass'] if s[0][-1][1] - s[0][0][1] > 0.4]
    assert sides
    for side in sides:
        points = model_points({'course_grass': [side]}, profiles)
        foot = min(p[1] for p in points)
        assert all(p[10] != -0.05 for p in points if abs(p[1] - foot) < 1e-3), side


def test_a_face_cell_wears_the_ground_it_continues():
    zone = rock_zone(['.#', '##'], [[31, 31], [31, 31]], ['  ', ' T'])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert at(faces, 1.75, 0.75) == [('rock', 1.31)]
    lawn = rock_zone(['.##~'], [[131, 131, 131, 0]])
    assert at(made_ground.faces(lawn, {'r': 1.0}), 2.25, 0.25) == [('grass', 1.31)]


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
    make_zone.dressed = lambda ring, dress, **kw: seen.append(ring) or []
    try:
        make_zone.bordered(zone, 'tile', {}, {})
    finally:
        make_zone.dressed = keep
    assert seen[0]['heights'][make_zone.skirt.BORDER_REACH][make_zone.skirt.BORDER_REACH + 3] == 31




def test_two_side_pieces_that_share_an_edge_have_no_gap_between_them():
    """Cape Brink's fall: a half course and a whole course bent one shared line each its own way and the sky showed between them."""
    shared = [(0.5, 0.0, 0.0), (0.5, 0.5, -0.25)]
    low = [(0.0, 0.2, 0.0), (0.0, 0.5, -0.15)]
    high = [(1.0, -0.5, 0.0), (1.0, 0.5, -0.5)]
    donor = dict(textures=[], materials=[dict(name='cliff01'), dict(name='cliff03')])
    profiles = dict(whole=dict(a_profile(), material=1), half=dict(a_profile(*HALF_ROWS), material=0))
    mesh = made_ground.model_of({'course_grass': [(low, shared), (shared, high)]}, {'course_grass': (None, profiles, 1.0)}, donor)['meshes'][0]
    points = list(struct.iter_unpack('<12f4B', mesh['data']))
    edge = {poly['material']: {(round(points[i][1], 1), round(points[i][2], 1)) for i in poly['faces'] if abs(points[i][0] - 50) < 1e-3} for poly in mesh['polys']}
    assert len(edge) == 2 and edge[0] == edge[1], edge


def course_lines(faces):
    return [line for role, sides in faces.items() if role.startswith('course_') for side in sides for line in side]


def test_a_corner_edge_leans_one_way_through_its_whole_height():
    """Cape Brink: the lawn's corner drew back one way and the top's the other, and the face ended in a long slant over the lawn."""
    zone = a_lawn_beside_a_top_over_water()      # a lawn face at 1.81 beside one at the top's 2.81 (no floor of FireRed's: the face stays low)
    bent = []
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare')
    # (a cap's lower line goes on along the cap's top edge to the one top, design 12-28: it bends there by that rule, the sides' lines do not)
    sides = [s for role, rows in faces.items() if role.startswith('course_') for s in rows if s[0][0] != s[1][0]]
    for line in (line for side in sides for line in side):
        a, b = line[0], line[-1]
        for p in line[1:-1]:
            t = (p[1] - a[1]) / (b[1] - a[1])
            if abs(p[0] - a[0] - (b[0] - a[0]) * t) > 1e-3 or abs(p[2] - a[2] - (b[2] - a[2]) * t) > 1e-3:
                bent.append(line)
    assert not bent, bent


def test_the_feet_of_two_sides_that_meet_at_a_corner_stand_on_one_line():
    """Cape Brink: the face over water started on its ledge and the face on sand was pushed out to the water's wall: a step in the courses."""
    zone = rock_zone(['##', '~.'], [[31, 31], [0, 31]], ['TT', '  '])
    feet = {(p[0], p[2]) for p in (line[0] for line in course_lines(made_ground.faces(zone, {'r': 1.0}, lambda role: 'bare'))) if 0.5 < p[0] < 1.5 and 0.5 < p[2] < 1.5 and p[1] == 0.31}
    assert len(feet) == 1, feet


def a_fall_beside_a_lawn():
    """A lawn at 1.81, a rock face, and a fall from 1.56 to 0.31 over three cells east of it."""
    zone = rock_zone(['.#.', '.#.', '.#.', '.#.', '.#.'], [[181, 181, 156], [181, 181, 135], [181, 181, 94], [181, 181, 52], [181, 181, 31]])
    zone['floor'] = ['ggg', 'ggf', 'ggf', 'ggf', 'ggg']
    zone['floor_kinds'] = {'g': 'grass', 'f': 'waterfall'}
    return zone


def a_lawn_beside_a_top_over_water():
    """A lawn at 1.81, a top at 2.81 east of it, water south of both. A low rock cell beside a higher one, for the mesher's crest and hip: no
    floor of FireRed's, so made_ground.clear_of_walks (which raises such a cell) stays out of it."""
    zone = rock_zone(['.###', '~~~~'], [[181] * 4, [0] * 4], ['   T', '    '])
    del zone['floor'], zone['floor_kinds']
    return zone


def beside_the_fall(zone):
    return [s for s in made_ground.sides(zone, {'r': 1.0}) if s['turn'] == 90 and s['line'] == 2.0 and s['high'] == 1.81]


def slanted_outline(shapes):
    """The edges of level ground that one face alone has and that run along neither axis."""
    used = {}
    for quads in shapes.values():
        for q in quads:
            if max(p[1] for p in q) - min(p[1] for p in q) < 1e-9:
                for a, b in zip(q, q[1:] + q[:1]):
                    if a != b:
                        used[frozenset((a, b))] = used.get(frozenset((a, b)), 0) + 1
    return [sorted(e) for e, n in used.items() if n == 1 and all(abs(a - b) > 1e-4 for a, b in (zip(*[(p[0], p[2]) for p in e])))]


def flats(faces):
    return {role: quads for role, quads in faces.items() if not role.startswith(('course_', 'bank_'))}


def lines_of(zone):
    return [s for role, sides in made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass').items() if role.startswith('course_') for s in sides]


def test_the_sides_of_one_run_share_one_lean_and_one_stack():
    run = beside_the_fall(a_fall_beside_a_lawn())
    assert len(run) == 10 and {(s['lean'], s['foot']) for s in run} == {(0.5, min(s['low'] for s in run))}, run


def test_a_lawn_s_crest_beside_a_fall_is_one_straight_line():
    zone = a_fall_beside_a_lawn()
    crest = {p[0] for left, right in lines_of(zone) for p in (left[-1], right[-1]) if left[-1][1] == 1.81 and 1.0 < p[0] < 2.0 and 1.0 <= p[2] <= 4.0}
    assert crest == {1.5}, crest


def test_a_fall_s_water_reaches_under_the_face_beside_it():
    faces = made_ground.faces(a_fall_beside_a_lawn(), {'r': 1.0}, lambda role: 'grass')
    edge = [p for q in faces['waterfall'] for p in q if p[0] < 2.0 and 1.5 <= p[2] <= 3.5]
    assert edge and {p[0] for p in edge} == {1.5}, edge


def test_a_crest_runs_straight_to_the_foot_of_a_higher_side():
    zone = a_lawn_beside_a_top_over_water()
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
    south = {p[2] for q in faces['grass'] for p in q if p[1] == 1.81 and 1.0 < p[0] <= 2.0 and p[2] > 0.0}
    assert south == {0.5}, south
    assert not holes(zone, (0.26, 0.26, 3.74, 1.74), lambda role: 'grass')


def test_no_level_ground_has_a_slanted_outline():
    """But at a tall corner's own point (rule F, D-2120): the lawn beside the top over water ends on the corner line, at (2.34, 0.72);
    and on the leaning face's last half cell at a flat's one corner (rule G), the crest (1.0, 1.0) to (1.5, 0.5)."""
    at_corner, crest = (2.3443, 1.81, 0.7181), [(1.0, 1.81, 1.0), (1.5, 1.81, 0.5)]
    near = lambda p: max(abs(a - b) for a, b in zip(p, at_corner)) < 1e-2
    for zone in (a_lawn_beside_a_top_over_water(), a_fall_beside_a_lawn()):
        found = slanted_outline(flats(made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')))
        assert not [e for e in found if not any(near(p) for p in e) and e != crest], found


def test_a_hip_runs_from_its_corner_to_the_lowest_foot():
    hip = [(2.0, -0.4, 1.2), (2.5, 2.81, 0.5)]      # to the bed: the top over water is a cliff (no ledge under it)
    lines = [line for side in lines_of(a_lawn_beside_a_top_over_water()) for line in side]
    assert [line for line in lines if hip == [line[0], line[-1]]]      # the side's one; no cap under it (rule F)
    assert [p for line in lines if line[0] == hip[0] for p in line if p[1] == 1.81 and abs(p[0] - 2.3443) < 1e-2 and abs(p[2] - 0.7181) < 1e-2]


def test_a_side_whose_low_ground_falls_away_is_closed_under_its_foot():
    assert not holes(a_lawn_beside_a_top_over_water(), (0.26, 0.26, 3.74, 1.74), lambda role: 'grass')


def pool_in_a_lawn():
    return rock_zone(['...', '.~.', '...'], [[31] * 3, [31, 0, 31], [31] * 3])


def test_the_shore_moves_no_point_of_the_land():
    faces = made_ground.faces(pool_in_a_lawn(), {'r': 1.0}, lambda role: 'grass')
    for q in faces['grass']:
        wide, deep = (max(p[n] for p in q) - min(p[n] for p in q) for n in (0, 2))
        if min(wide, deep) > 0.25:      # not a strip on the wall
            assert all(float(2 * p[0]).is_integer() and float(2 * p[2]).is_integer() for p in q), q


def test_the_strip_on_the_water_wall_wears_the_ground_above_it():
    lawn = rock_zone(['.#', '~~'], [[71, 71], [0, 0]])
    top = rock_zone(['.#', '~~'], [[31, 31], [0, 0]], [' T', '  '])
    assert not [r for r, h in at(flats(made_ground.faces(top, {'r': 1.0}, lambda role: 'grass')), 1.75, 1.1) if h > 0], 'a top over water is a cliff: no strip'
    for zone, x, role, high in ((lawn, 1.75, 'grass', 0.31),):
        faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
        assert at(flats(faces), x, 1.1) == [(role, high)], at(flats(faces), x, 1.1)
        assert 'shore' not in faces or all(max(p[1] for p in q) > min(p[1] for p in q) for q in faces['shore'])


def test_two_strips_cover_a_pool_s_corner():
    headland = rock_zone(['.~', '~~'], [[31, 0], [0, 0]])
    faces = made_ground.faces(headland, {'r': 1.0}, lambda role: 'grass')
    assert [over(flats(faces), x, z) for x, z in ((1.11, 1.05), (1.05, 1.11))] == [['grass'], ['grass']]


def test_a_half_course_s_top_band_stays_rock_at_an_inside_corner():
    """Cape Brink (9.25, 22.75): two half-course sides meet, their 45-degree bands add to an up-part of 0.82 and wore the lawn's picture."""
    one = ([(0, 0.0, 2.0), (0, 0.5, 1.5)], [(2, 0.0, 2.0), (2.5, 0.5, 1.5)])      # faces south
    two = ([(2, 0.0, 2.0), (2.5, 0.5, 1.5)], [(2, 0.0, 4.0), (2.5, 0.5, 4.0)])      # faces west
    half = a_profile(0.5, backs=(0.0, 1.0), ups=(0.0, 1.0))
    mesh = made_ground.course_mesh({'course_grass': [one, two]}, {'course_grass': (None, dict(whole=None, half=dict(half, material=0)), 1.0)})
    points = list(struct.iter_unpack('<12f4B', mesh['data']))
    assert max(p[4] for p in points) <= 0.6 + 1e-6
    assert all(abs(math.hypot(p[3], p[4], p[5]) - 1) < 1e-5 for p in points)
    rock = dict(maps=[('CliffTex01', 0), ('GroundTex01', 1)], values={})
    for poly in mesh['polys']:
        for i in range(0, len(poly['faces']), 3):
            up = sum(points[v][4] for v in poly['faces'][i:i + 3]) / 3
            assert gf2glb.choose('FieldCliffShader01', rock, None, up, 0.0)[0] == 'CliffTex01'


def _pool(top):
    """A pool of three cells in a route's lawn with sand on its east side; `top` is the row north of it."""
    cells = [top, '.~~~.', '.....']
    return dict(kind='route', zone='t', cells=cells, walls=['     '] * 3, heights=[[0] * 5] * 3, tops=['     '] * 3,
                floor=['ggggg', 'ggggs', 'ggggg'], floor_kinds={'g': 'grass', 's': 'sand'}, entrances=[])


def test_a_closed_pool_s_walls_all_wear_one_row():
    shapes = made_ground.faces(_pool('.....'), {}, lambda role: role)
    assert shapes['bank_grass'] and 'bank_sand' not in shapes


def test_water_that_reaches_the_edge_keeps_each_side_s_own_row():
    shapes = made_ground.faces(_pool('..~..'), {}, lambda role: role)
    assert shapes['bank_grass'] and shapes['bank_sand']


def test_a_pool_s_one_row_is_its_water_walls_alone():
    """The sand above a closed pool's ledge keeps its own rock: the pool's row once dressed the course over it too (grass stripes on the steps)."""
    zone = _pool('.....')
    zone['heights'] = [[0] * 5, [0, 0, 0, 0, 131], [0] * 5]      # the sand cell stands a ledge above the water
    shapes = made_ground.faces(zone, {}, lambda role: role)
    assert shapes['bank_grass'] and 'bank_sand' not in shapes
    assert shapes.get('course_bare') and 'course_grass' not in shapes, sorted(shapes)


def test_a_quad_a_lean_draws_to_a_triangle_is_one_triangle_that_looks_up():
    """Two drops moved two corners of a top onto one point: it was written as two triangles on the same three points, one wound down, and
    showed as a dark hole (Two Island)."""
    zone = dict(zone='z', kind='town', width=3, height=3, cells=['###', '###', '~##'], walls=['rrr', 'rrr', ' rr'],
                heights=[[31, 31, 31], [31, 31, 31], [0, 31, 31]], tops=['   ', '  T', '   '],
                floor=['   ', '   ', 'g  '], floor_kinds={'g': 'grass'})
    seen = set()
    for quads in made_ground.faces(zone, TOPS).values():
        for q in quads:
            for n in (1, 2):
                a, b, c = q[0], q[n], q[n + 1]
                u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
                normal = [u[i] * v[j] - u[j] * v[i] for i, j in ((1, 2), (2, 0), (0, 1))]
                if max(map(abs, normal)) <= 1e-6:
                    continue
                assert frozenset((a, b, c)) not in seen, 'the same three points twice'
                seen.add(frozenset((a, b, c)))
                assert not (a[1] == b[1] == c[1] and normal[1] < 0), 'a flat face wound down'


def test_a_leaning_run_s_end_is_closed_where_it_meets_an_upright_run():
    """The end triangle between a leaning south side and the upright side that goes on from it had no face: a light gap in the ledge."""
    zone = dict(zone='z', kind='town', width=2, height=3, cells=['##', '##', '.#'], walls=['rr', 'rr', ' h'])
    assert not unshared(triangles(made_ground.faces(zone, {'r': 0.5, 'h': 0.5})), (0.26, 0.26, 1.74, 2.74))


def test_past_an_edge_the_top_is_the_laid_ground_s_not_the_zone_s_as_written():
    """A building parted the rock's top in two when the ground was laid; the ring read one patch and stood a course and a half over the grid."""
    import make_zone
    zone = dict(rock_zone(['#####'], [[31, 31, 31, 31, 181]], ['TTTTT']), width=5, height=1, border='rrrr', zone='t')
    seen = []
    keep = make_zone.dressed
    make_zone.dressed = lambda ring, dress, **kw: seen.append(ring) or []
    try:
        make_zone.bordered(zone, 'tile', {}, {}, housed={(3, 0)})
    finally:
        make_zone.dressed = keep
    reach = make_zone.skirt.BORDER_REACH
    assert seen[0]['heights'][reach - 1][reach + 2] == 31


def test_past_an_edge_a_rock_cell_wears_one_plate_and_a_face_where_the_heights_differ(monkeypatch):
    """The ring stood two lawn plates a cell with no sides: the camera looked under the upper ones at the lower."""
    import make_zone
    zone = dict(rock_zone(['#####'], [[31, 31, 31, 31, 181]], ['TTTTT']), width=5, height=1, border='rrrr', zone='t')
    seen = {}
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): seen.update(shapes) or {})
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='made', at=[0, 0, 0]), set()))
    dress = dict(floor=dict(grass='lawn'), ground=[((None,), dict(rock=1, wall=2))])
    monkeypatch.setattr(make_zone, 'dressed', lambda ring, dress, **kw: [dict(model='lawn', at=[0.5 + x, 2.31, 0.5 + z]) for z in range(ring['height']) for x in range(ring['width']) if ring['walls'][z][x] == 'r'])
    pieces, _ = make_zone.bordered(zone, 'tile', {}, dress, housed={(3, 0)}, world='w', files=set())
    assert [p['model'] for p in pieces] == ['made'], 'no lawn plate over or under a rock cell'
    steps = [q for q in seen['wall'] if {p[1] for p in q} == {1.31, 2.81}]
    assert steps and all(len({p[0] for p in q}) == 1 or len({p[2] for p in q}) == 1 for q in steps)
    cells = [(min(p[0] for p in q), min(p[2] for p in q)) for q in seen['rock']]
    assert len(cells) == len(set(cells)), 'one plate a cell'


def test_past_an_edge_rock_that_has_its_own_sides_wears_no_cliff_cut(monkeypatch):
    """Two Island's west edge: grass cliff cuts stood on the ring's rock sides, their fringe torn over the face, sky through them
    (BUG-5e1a7bc1)."""
    import make_zone
    zone = dict(rock_zone(['#####'], [[31, 31, 31, 31, 181]], ['TTTTT']), width=5, height=1, border='rrrr', zone='t', kind='town')
    monkeypatch.setattr(make_zone.made_ground, 'model_of', lambda shapes, wear, donor, rim=(): {})
    monkeypatch.setattr(make_zone, 'made_piece', lambda world, model, donor, zone: (dict(model='made', at=[0, 0, 0]), set()))
    cut = dict(model='cut', length=1, top=1.0)
    dress = dict(floor=dict(grass='lawn'), wall='wall', edges=dict(r=cut), ground=[((None,), dict(rock=1, wall=2))])
    pieces, _ = make_zone.bordered(zone, 'tile', {}, dress, housed={(3, 0)}, world='w', files=set())
    assert {p['model'] for p in pieces} == {'made'}, 'the ring\'s rock is its plate and sides alone'
    bare, _ = make_zone.bordered(zone, 'tile', {}, dict(dress, ground=[]), housed={(3, 0)})
    assert 'cut' in {p['model'] for p in bare}, 'a ring with no rock of its own keeps the cut'


def test_no_ring_of_rock_stands_on_a_summit_s_flank():
    """Mt. Ember's summit: its ring of rock past the edges stood a cell high beside and south of a flank three courses down."""
    import make_zone
    zone = dict(rock_zone(['.....', '#####'], [[0] * 5] * 2, [' ' * 5] * 2), kind='cave', sky=True, width=5, height=2, border='rrrr', zone='s')
    dress = dict(floor=dict(cave='floor'), wall='wall', edges=dict(r=dict(model='cut', length=1, top=1.0)))
    pieces, _ = make_zone.bordered(zone, 'tile', {}, dress)
    assert pieces and max(p['at'][2] for p in pieces) <= 1, 'north of the floor and beside it alone'
    under, _ = make_zone.bordered(dict(zone, sky=False), 'tile', {}, dress)
    assert max(p['at'][2] for p in under) > 2, 'a cave under rock keeps its whole ring'


def sloped_wall():
    """The model of one wall quad rising 0.5 over 0.5 back, beside a lid whose rows hold the lip's own third set."""
    shapes = {'wall': [((0.0, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 0.5, 0.5), (0.0, 0.5, 0.5))], 'lid': [((0.0, 0.5, 0.0), (0.0, 0.5, 0.5), (1.0, 0.5, 0.5), (1.0, 0.5, 0.0))]}
    rows = {3: ((1, 0, 0), (0, 1, 0)), 5: ((1, 0, 0), (0, 1, 0))}
    mesh = made_ground.model_of(shapes, {'wall': (0, None, 1.0), 'lid': (1, rows, 1.0)}, dict(textures=[], materials=[dict(name='a'), dict(name='b')]))['meshes'][0]
    size = 4 * (6 + 2 * 2)
    wall = next(p for p in mesh['polys'] if p['material'] == 0)
    return [struct.unpack_from('<10f', mesh['data'], v * size) for v in sorted(set(wall['faces']))]


def test_a_made_slope_has_no_lip_layer():
    """The slope's third set ran like its picture, and the piece writer laid the ground's lip over the whole face: bright sheets and dark smears."""
    assert all(corner[8:10] == pytest.approx((-0.05, 0.0)) for corner in sloped_wall())


def test_a_made_slope_is_stored_no_flatter_than_a_side():
    """A step of 0.5 lay at 45 degrees, up-part 0.71, and the piece writer gave it the ground's picture."""
    for corner in sloped_wall():
        assert corner[4] <= 0.6 + 1e-6
        assert math.hypot(*corner[3:6]) == pytest.approx(1.0)
    assert gf2glb.choose('FieldCliffShader01', dict(maps=[('CliffTex01', 0)], values={}), None, sloped_wall()[0][4], 0.0)[0] == 'CliffTex01'


def test_a_road_with_no_material_of_its_own_wears_the_floors_soil_layer(monkeypatch):
    """Sevii's sand paths were plain lawn: dress.json names `soil01_com`, which is the second layer of the floor's material and no material."""
    model = {'materials': [{'name': 'grass01_com_soil01_com', 'values': {'UV_tex02': 2}}], 'textures': [], 'meshes': []}
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: (model, {}, 'tex', None) if a[3]['from'] == 'road001' else None)
    monkeypatch.setattr(make_zone, 'material_of', lambda m, prefix: 0 if 'grass01_com_soil01_com'.startswith(prefix) else None)
    monkeypatch.setattr(make_zone, 'worn_of', lambda world, m, s, t, found: (('donor',), found, 1.0))
    monkeypatch.setattr(make_zone.made_land, 'sample', lambda m, wanted: (0, {3: 'uv', 5: 'band'}))
    monkeypatch.setattr(make_zone, 'kind_ground', lambda *a: [])
    monkeypatch.setattr(make_zone, 'Pictures', lambda *a: None)
    got = make_zone.ground_wear('r', 'w', 'k', {'from': 'road001', 'floor': 'grass01_com_soil01_com', 'path': 'soil01_com'}, {})
    roles = got[0][1]
    assert roles['ground'][1] == {3: 'uv', 5: 'band'}
    assert 7 in roles['path'][1] and 7 not in roles['ground'][1]
    assert roles['path'][1][3] == 'uv' and roles['path'][1][5] == [(0.0, 0.0, make_zone.made_land.MASK_ALONG / 2), (0.0, 0.0, 1.0 - make_zone.made_land.MASK_SOIL)]


def test_a_flower_bed_wears_lets_gos_flowers_on_its_ground():
    zone = {'zone': 'z', 'cells': ['...'], 'heights': [[0, 31, 0]], 'flowers': [[1, 0]]}
    got = make_zone.dressed(zone, {'floor': {'ground': 'g'}, 'flower': ('pieces/f.glb', 0.014)}, set(), set(), ground=False)
    assert [(r['model'], r['at']) for r in got] == [('pieces/f.glb', [1.5, 0.324, 0.5])]


def test_memorial_pillar_stands_on_firereds_monument():
    """It had no pillar: Let's Go has no part for one, so it is made by rule in FireRed's cells (R15)."""
    courses = make_zone.made_gates.parts('pillar', 1)
    wide = [b[1] - b[0] for _, b in courses]
    assert wide == sorted(wide, reverse=True) and wide[0] <= 2.0 and courses[-1][1][3] > 2.0
    with open(make_zone.DRESS, encoding='utf-8') as f:
        row = json.load(f)['furnished']['memorial_pillar'][0]
    assert row['cells'] == [8, 41, 2, 3] and row['rule'] == 'pillar'


def test_a_soil_road_says_its_soil_weight_at_every_corner():
    """The soil layer lies only where a vertex colour's red says soil: the road's cells carried none and were lawn (Memorial Pillar's sand)."""
    import gf2glb
    import made_land
    quad = [(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 0.0, 0.0)]
    rows = {3: [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]}
    wear = {'ground': (0, rows, 1.0), 'path': (0, made_land.soil_rows(rows), 1.0)}
    got = made_ground.model_of({'ground': [quad], 'path': [quad]}, wear, {'textures': [], 'materials': [{}]})
    red = []
    for mesh in got['meshes']:
        _, cols = gf2glb.decoded(mesh)
        red.append(sorted({c[0] for c in cols[7]}) if 7 in cols else None)
    assert red == [None, [255]]


def test_no_level_face_of_a_masss_top_is_wound_down():
    """A top beside an inner corner is a quad with a corner on its own side: split the wrong way, one half looked down (a hole)
    and the other stuck out past the corner as a stray triangle."""
    zone = dict(kind='route', width=5, height=5, cells=['#####', '#####', '#####', '.####', '.....'],
                walls=['rrrrr', 'rrrrr', 'rrrrr', ' rrrr', '     '], floor=['     ', '     ', '     ', 'g    ', 'ggggg'],
                floor_kinds={'g': 'grass'}, heights=[[31] * 5] * 5, tops=['TTTTT', '    T', '  T  ', '     ', '     '],
                grass=[], doors=[], joins=[], spots=[])
    down = []
    for role, quads in made_ground.faces(made_ground.laid(zone), {'r': 1.0}).items():
        for q in quads:
            for n in (1, 2):
                a, b, c = q[0], q[n], q[n + 1]
                if a[1] == b[1] == c[1] and (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) < -1e-4:
                    down.append((role, q))
    assert down == []


def test_a_cliff_over_water_is_one_face_from_its_crest_to_the_bed():
    """One Island and Navel Rock: a low shore's ledge and lipped wall stood under the cliff, and two patches above them did not hold."""
    zone = dict(rock_zone(['...', '###', '~~~'], [[81] * 3, [81] * 3, [0] * 3]), kind='town')
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
    assert 'bank_grass' not in faces
    assert not [q for q in flats(faces).values() for q in q if all(abs(p[1] - 0.31) < 1e-6 for p in q)], 'no strip at the land\'s level'
    pairs = faces['course_grass']
    near = [(a, b) for left, right in pairs for a, b in [(left[0], left[-1]), (right[0], right[-1])] if a[2] > 2.0]
    assert len(near) == 12 and all(abs(a[1] + 0.4) < 1e-6 and abs(a[2] - 2.2) < 1e-6 and abs(b[1] - 0.81) < 1e-6 and abs(b[2] - 1.75) < 1e-6 for a, b in near), near
    low = dict(rock_zone(['...', '...', '~~~'], [[31] * 3, [31] * 3, [0] * 3]), kind='town')
    faces = made_ground.faces(low, {'r': 1.0}, lambda role: 'grass')
    assert len(faces['bank_grass']) == 6 and [1 for q in faces['grass'] if all(abs(p[1] - 0.31) < 1e-6 and p[2] >= 2.0 - 1e-6 for p in q)], 'a low shore stays'


def test_a_pier_s_edge_is_wood_down_to_the_bed_and_no_earth_shows_under_a_plank():
    """One Island's pier: the deck's cells were land, so the lawn's lipped water wall stood under both long edges."""
    zone = dict(kind='town', cells=['...', '~.~', '~.~'], walls=['   '] * 3, tops=['   '] * 3, floor=['ggg', 'gkg', 'gkg'], floor_kinds={'g': 'grass', 'k': 'plank'},
                heights=[[31, 31, 31], [0, 31, 0], [0, 31, 0]])
    faces = made_ground.faces(zone, {}, lambda role: 'grass')
    xs = lambda left, right: {left[0][0], right[0][0]}
    assert not [s for s in faces.get('bank_grass', []) if xs(*s) in ({0.8}, {2.2})], 'no water wall of the lawn under the deck'
    assert [s for s in faces['bank_grass'] if {s[0][0][2], s[1][0][2]} == {1.2}], "the lawn's own shore stays"
    upright = [q for q in faces['pier'] if max(p[1] for p in q) - min(p[1] for p in q) > 0.01]
    stands = {(x, round(min(p[1] for p in q), 2), round(max(p[1] for p in q), 2)) for q in upright for x in {p[0] for p in q}}
    assert stands == {(0.8, 0.11, 0.31), (2.2, 0.11, 0.31), (1.0, -0.4, 0.11), (2.0, -0.4, 0.11)}, stands
    assert [q for q in faces['plank'] if {p[0] for p in q} == {0.8, 1.0}], 'the deck keeps its strip'


def test_a_cave_s_sloped_rock_is_the_course_s_sides():
    """Design 12-25 step 2 (BUG-847fbea9): the slope is the wall. Every foot on the walk's line, every crest half a cell behind it."""
    shapes = made_ground.faces(_cave(*(['#' * 9] * 3 + ['.' * 9])), {'r': 1.0}, lambda role: 'cave')
    inside = lambda q: all(0 <= p[0] <= 9 and 0 <= p[2] <= 4 for p in q)
    sides = [s for s in shapes['course_cave'] if inside(s[0] + s[1]) and s[0][0][1] == 0.0]
    assert len(sides) == 18 and not [q for q in shapes.get('wall', ()) if inside(q)]
    assert {(p[2], p[1]) for s in sides for p in (s[0][0], s[1][0])} == {(3.0, 0.0)}
    assert {(p[2], p[1]) for s in sides for p in (s[0][-1], s[1][-1])} == {(2.5, 1.0)}
    lines = [(tuple(left), tuple(right)) for left, right in sorted(sides, key=lambda s: s[0][0][0])]
    assert all(a[1] == b[0] for a, b in zip(lines, lines[1:])) and len({l for s in lines for l in s}) == 19
    assert lines[0][0][0][0] == 0.0 and lines[0][1][0][0] == 0.5, "left is the viewer's left: the front looks at the walk"


def test_a_cave_s_corners_and_tiers_are_sides_that_come_to_points_and_every_front_looks_up():
    for rows in (['...', '.#.', '...'], ['###', '#.#', '###'], ['#.', '.#']):
        shapes = made_ground.faces(_cave(*rows), {'r': 1.0}, lambda role: 'cave')
        assert not [q for q in shapes.get('wall', ()) if all(0 <= p[0] <= len(rows[0]) and 0 <= p[2] <= len(rows) for p in q)], rows
        for left, right in shapes['course_cave']:
            assert left[0][1] <= right[0][1] + 1e-6 >= left[0][1] and left[-1][1] > left[0][1], rows
            points = left + [p for p in right[::-1] if p not in left]      # round the face
            a = points[0]
            up = [sum((b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]) for b, c in zip(points[::-1][:-1], points[::-1][1:]))]
            assert abs(up[0]) > 1e-6, (rows, left, right)


def test_a_cave_s_course_sides_are_modelled_to_the_end_with_the_rim_on_the_crest_s_row():
    """A ladder, a flight and a hot spring beside the slopes; the walk keeps its level faces on its own cell lines."""
    zone = _cave('######', '#....#', '#.~..#', '######', floor=['......', '.l..s.', '......', '......'], floor_kinds={'l': 'ladder', 's': 'stairs'},
                 heights=[[0] * 6, [0, 0, 0, 0, 50, 0], [0] * 6, [0] * 6])
    shapes = made_ground.faces(zone, {'r': 1.0}, lambda role: 'cave')
    for x, z in ((2, 1), (3, 2), (4, 2)):
        assert any({(p[0], p[2]) for p in q} == {(x, z), (x, z + 1), (x + 1, z), (x + 1, z + 1)} and len({p[1] for p in q}) == 1
                   for q in shapes['cave']), (x, z)
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=(1.0, 0.5) if u >= 0.9 else None, colour=(255, 255, 255, 255)) for u in (0.0, 0.37, 0.9, 1.0)]
    wear = {'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=1.0, donor='d')}, 1.0)}
    model = made_ground.model_of({'course_cave': shapes['course_cave']}, wear, dict(textures=[], materials=[{}]))
    mesh = model['meshes'][-1]
    corners = [struct.unpack_from('<12f', mesh['data'], at) for at in range(0, len(mesh['data']), 52)]
    crest = [c for c in corners if abs(c[9] - 1.0) < 1e-6]      # the second set's v: the donor's row
    assert crest and all(c[10:12] == (c[10], 0.5) and abs(c[10] + 0.05) > 1e-3 for c in crest if abs(c[8]) > 0.06)
    assert all(abs(c[10] + 0.05) < 1e-6 for c in corners if c[9] < 0.3)


def _meshed(*cells, rate=0.5):
    """(the course's sides of a made cave, the u of each of their points [(x, y, z, u)])."""
    shapes = made_ground.faces(_cave(*cells), {'r': 1.0}, lambda role: 'cave')
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u in (0.0, 1.0)]
    wear = {'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=rate, donor='d')}, 1.0)}
    mesh = made_ground.model_of({'course_cave': shapes['course_cave']}, wear, dict(textures=[], materials=[{}]))['meshes'][-1]
    corners = [struct.unpack_from('<12f', mesh['data'], at) for at in range(0, len(mesh['data']), 52)]
    scale = made_ground.UNITS
    return shapes, [(c[0] / scale, c[1] / scale, c[2] / scale, c[8]) for c in corners]


def _u_at(points, x, y, z):
    return {round(p[3], 4) for p in points if abs(p[0] - x) < 1e-3 and abs(p[1] - y) < 1e-3 and abs(p[2] - z) < 1e-3}


def test_a_cave_s_picture_reads_one_value_where_two_faces_meet():
    """u goes by each point's own place along its side's level edge (design cave-corners 12-28). The turns run round (rule R, D-2312:
    this test demanded the square hip and the valley's two sides until then): an outer turn's upright lines each read one value, so
    the picture runs on round it and into the straight wall on both sides; an inner turn's fan runs CHORDS pieces and each still reads
    two values or more; a straight wall rises by its own cells."""
    shapes, points = _meshed(*(['.' * 8] * 2 + ['..####..'] * 4 + ['.' * 8] * 2))
    sides = shapes['course_cave']
    for x, z, cx, cz in ((2, 2, 3, 3), (6, 2, 5, 3), (2, 6, 3, 5), (6, 6, 5, 5)):
        turn = [s for s in sides if all(min(x, cx) - 1e-3 <= p[0] <= max(x, cx) + 1e-3 and min(z, cz) - 1e-3 <= p[2] <= max(z, cz) + 1e-3
                                        for line in s for p in line)]
        assert len(turn) == made_ground.CHORDS, (x, z, turn)
        for side in turn:
            for line in side:
                ends = [_u_at(points, *line[0]), _u_at(points, *line[-1])]
                # (rule U, D-2317: where a round meets itself the line reads two places a whole count of pictures apart, one picture)
                assert all(len({round(u % 1, 3) % 1 for u in end}) == 1 for end in ends), (line, ends)
    shapes, points = _meshed('######', '######', '##..##', '##..##', '######', '######')
    for x, z in ((2, 2), (4, 2), (2, 4), (4, 4)):
        fan = [s for s in shapes['course_cave'] if tuple(s[0][0]) == (x, 0, z) == tuple(s[1][0])]
        assert len(fan) == made_ground.CHORDS, (x, z)      # each of their triangles holds two values or more: below
    for quad in zip(*[iter(points)] * 4):
        if len({p[:3] for p in quad}) == 3:
            for corners in (quad[:3], (quad[0], quad[2], quad[3])):
                if len({p[:3] for p in corners}) == 3:
                    assert len({round(p[3], 4) for p in corners}) >= 2, corners
    shapes, points = _meshed(*(['#' * 9] * 3 + ['.' * 9]))
    along = [_u_at(points, i / 2, 0, 3) for i in range(1, 18)]
    assert all(len(u) == 1 for u in along) and [round(max(b) - max(a), 4) for a, b in zip(along, along[1:])] == [0.25] * 16, along


def test_stubs_thin_walls_and_narrow_ways_close_in_the_cave_s_slopes():
    shapes, _ = _meshed('...', '.#.', '...')
    # (a block one cell wide: its slopes end on a level top 0.4 across, no point in the middle, BUG-5e1a7c44)
    assert len(shapes['course_cave']) == 12 and {tuple(line[-1]) for s in shapes['course_cave'] for line in s} == {(x, 1.0, z) for x in (1.3, 1.7) for z in (1.3, 1.7)}
    above = lambda got, cells: [q for r, qs in got.items() if r != 'course_cave' for q in qs if min(p[1] for p in q) > 0.5 and all(0 <= p[0] <= len(cells[0]) and 0 <= p[2] <= len(cells) for p in q)]
    level = lambda got: [p for q in above(got, ['...'] * 3) for p in q]
    assert {(p[0], p[1], p[2]) for p in level(shapes)} == {(x, 1.0, z) for x in (1.3, 1.7) for z in (1.3, 1.7)}      # nothing but the top
    shapes, _ = _meshed('...', '###', '...')
    assert {(p[1], p[2]) for p in level(shapes)} == {(1.0, 1.3), (1.0, 1.7)}
    assert {p[2] for s in shapes['course_cave'] for line in s for p in line if p[1] == 1.0 and 0 <= p[0] <= 3} == {1.3, 1.7}
    shapes, _ = _meshed('###', '#.#', '#.#', '###')
    along = [(line[0][0], line[-1][0]) for s in shapes['course_cave'] for line in s if line[0][1] == 0 and 1 < line[0][2] < 3 and 0 <= line[0][0] <= 3]
    assert {a for a, _ in along} == {1, 2} and {b for _, b in along} == {0.5, 2.5}


def test_a_cave_s_second_course_starts_behind_the_first_crest():
    """Design 12-25 step 4: one step from a walk stands one course, two and three steps two, from four on three."""
    cave = _cave(*['.######'] * 3)
    half = made_ground.surface(cave, {'r': 1.0})
    assert [half[2 * x, 2][0] for x in range(1, 7)] == [1.0, 2.0, 2.0, 3.0, 3.0, 3.0]
    level = [q for q in made_ground.faces(cave, {'r': 1.0}, lambda role: 'cave')['lid']
             if all(p[1] == 1.0 for p in q) and all(0 <= p[0] <= 7 and 0 <= p[2] <= 3 for p in q)]
    assert (min(p[0] for q in level for p in q), max(p[0] for q in level for p in q)) == (1.5, 2.0)
    thick = _cave('.', '#', '#', '#', '.')
    half = made_ground.surface(thick, {'r': 1.0})
    assert [half[0, 2 * z][0] for z in (1, 2, 3)] == [1.0, 2.0, 1.0]
    got = made_ground.faces(thick, {'r': 1.0}, lambda role: 'cave')
    # (the second course of a wall one cell wide ends on its own level top, 0.4 across, BUG-5e1a7c44)
    crest = [p for r, qs in got.items() if r != 'course_cave' for q in qs if all(p[1] == 2.0 and 0 <= p[0] <= 1 and 2 <= p[2] <= 3 for p in q) for p in q]
    assert {p[0] for p in crest} == {0.0, 0.5, 1.0} and {p[2] for p in crest} == {2.3, 2.7}
    assert {p[2] for s in got['course_cave'] for line in s for p in line if p[1] == 2.0 and 0 <= p[0] <= 1 and 2 <= p[2] <= 3} == {2.3, 2.7}


def test_a_cave_s_cell_by_a_walk_s_inside_corner_stands_one_course():
    """Design 12-25, mend A: counted through sides only, the diagonal cell stood two and pinched the ledge out on every inside corner."""
    cave = _cave('######', '######', '##..##', '##..##', '######', '######')
    half = made_ground.surface(cave, {'r': 1.0})
    assert [half[2 * x, 2 * z][0] for x, z in ((1, 1), (4, 1), (1, 4), (4, 4))] == [1.0] * 4


def test_a_cave_s_rim_is_laid_where_z_is_past_x():
    """Design 12-25, mend B: the rim's third set ran by x - z, below zero over half of every cave, where the piece writer lays none."""
    shapes = made_ground.faces(_cave(*(['##'] * 9 + ['..'])), {'r': 1.0}, lambda role: 'cave')
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=(1.0, 0.5) if u >= 0.9 else None, colour=(255, 255, 255, 255)) for u in (0.0, 0.9, 1.0)]
    wear = {'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=0.5, donor='d')}, 1.0)}
    mesh = made_ground.model_of({'course_cave': shapes['course_cave']}, wear, dict(textures=[], materials=[{}]))['meshes'][-1]
    corners = [struct.unpack_from('<12f', mesh['data'], at) for at in range(0, len(mesh['data']), 52)]
    crest = [c for c in corners if abs(c[9] - 1.0) < 1e-6]
    assert [c for c in crest if abs(c[0] / made_ground.UNITS - 1) < 1e-3 and abs(c[2] / made_ground.UNITS - 8.5) < 1e-3]
    assert all(c[10] > -0.04 for c in crest)
    # (rule U, D-2317: the place is the wall's own length walked, no longer x less z; this wall looks south, so it grows eastward)
    straight = [c for c in crest if abs(c[2] / made_ground.UNITS - 8.5) < 1e-3 and -1e-3 < c[0] / made_ground.UNITS < 2.001]
    assert len(straight) > 2 and all(abs((c[8] - straight[0][8]) - (c[0] - straight[0][0]) / made_ground.UNITS * 0.5) < 1e-4 for c in straight)


def test_a_cave_s_band_wears_its_row_s_material():
    shapes = made_ground.faces(_cave('######', '#....#', '######'), {'r': 1.0}, lambda role: 'cave')
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255), material=m)
            for u, m in ((0.0, 0), (0.37, 0), (0.9, 1), (1.0, 1))]
    wear = {'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=1.0, donor='d')}, 1.0)}
    mesh = made_ground.model_of({'course_cave': shapes['course_cave']}, wear, dict(textures=[], materials=[{}, {}]))['meshes'][-1]
    heights = {}
    for poly in mesh['polys']:
        for at in poly['faces']:
            heights.setdefault(poly['material'], set()).add(round(struct.unpack_from('<12f', mesh['data'], at * 52)[9], 2))
    assert heights == {0: {0.0, 0.37}, 1: {0.37, 0.9, 1.0}}

def _cave_rows():
    return [dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u in (0.0, 1.0)]


def _to_its_end(zone, row=lambda role: 'cave'):
    """faces() and then model_of() over every role they lay (R3)."""
    faces = made_ground.faces(zone, TOPS, row)
    whole = dict(high=1.0, rows=_cave_rows(), material=0, rate=0.5, donor='d')
    wear = {r: ((None, {'whole': whole}, 1.0) if r.startswith(made_ground.COURSED) else (0, None, 0.25)) for r in faces}
    made_ground.model_of(faces, wear, dict(textures=[], materials=[{}]))
    return faces


def _rock_points(faces):
    return [p for r, v in faces.items() if r == 'lid' or r.startswith(made_ground.COURSED) for it in v for p in (it if r == 'lid' else it[0] + it[1])]


def _over_the_line(zone, faces):
    """The points of made rock in a stood one's column that stand over the line from his cell's middle at his floor."""
    tan = math.tan(math.radians(zone['pitch']))
    heights = zone.get('heights') or [[0] * len(r) for r in zone['cells']]
    rock = {r: v for r, v in faces.items() if r == 'lid' or r.startswith(made_ground.COURSED)}
    out = []
    for x, z in zone['stood']:
        floor = heights[z][x] / 100
        for t in triangles(rock):
            for p in list(t) + [tuple((t[a][k] + t[b][k]) / 2 for k in range(3)) for a, b in ((0, 1), (1, 2), (2, 0))]:
                if x + 0.02 < p[0] < x + 0.98 and p[2] > z + 1 - 1e-6 and p[1] > floor + (p[2] - z - 0.5) * tan + 0.011:
                    out.append(p)
    return out


def test_no_made_rock_stands_higher_than_the_camera_s_line_to_somebody_north_of_it():
    """Two Island's ball, a man in Dunsparce Tunnel and Navel Rock's HO-OH lay behind made rock. The line is read where a cave's rock
    stands (its crest on its cell's middle line), and the rock comes down by whole courses (BUG-5e1a7c44, rule W)."""
    zone = dict(kind='cave', cells=['#####', '##.##', '#####', '#####'], heights=[[0] * 5 for _ in range(4)], walls=['rrrrr'] * 4)
    plain = made_ground.surface(zone, TOPS)
    seen = made_ground.surface(dict(zone, stood=[(2, 1)], pitch=46), TOPS)
    assert seen == plain and plain[4, 4][0] == 1.0 and plain[4, 6][0] == 2.0, 'a course a cell, leaning half a cell a course, lies under 46 degrees'
    up = dict(zone, heights=[[0] * 5, [0] * 5, [100] * 5, [100] * 5], stood=[(2, 1)], pitch=46)
    seen = made_ground.surface(up, TOPS)
    plain_up = made_ground.surface({k: v for k, v in up.items() if k not in ('stood', 'pitch')}, TOPS)
    assert plain_up[4, 4][0] == 2.0 and seen[4, 4][0] == seen[5, 5][0] == 1.0 and seen[0, 4] == plain_up[0, 4], (seen[4, 4], seen[0, 4])
    assert not _over_the_line(up, _to_its_end(up))
    thin = dict(kind='cave', cells=['#####', '##.##', '#####', '.....'], heights=[[0] * 5 for _ in range(4)], walls=['rrrrr'] * 3 + ['     '], stood=[(2, 1)], pitch=46)
    assert made_ground.surface(thin, TOPS)[4, 4][0] == 0.51, 'a wall one cell thick keeps the line at its north edge (Icefall B1F (21,8))'
    assert not _over_the_line(thin, _to_its_end(thin))
    assert made_ground.surface(dict(zone, stood=[(4, 2)], pitch=46), TOPS)[8, 4][0] == 0.0, 'one who stands in rock has none on him'


STAIR = ['..........', '##........', '###.......', '####......', '#####.....', '######....', '######....', '##########']


def test_the_camera_s_step_leaves_a_cave_s_stepped_wall_on_whole_courses():
    """BUG-5e1a7c44 (Ruby Path 1F (21,14), B3F (14,13)): a mass whose edge steps one cell across, one down, somebody stood at two steps."""
    zone = _cave(*STAIR, stood=[(2, 1), (4, 3)], pitch=46)
    half = made_ground.surface(zone, TOPS)
    parts = sorted({h for h, r in half.values() if r == 'lid' and abs(h - round(h)) > 1e-6})
    assert not parts, ('rock at a part of a course', parts)
    assert half == made_ground.surface(_cave(*STAIR), TOPS), 'the wall behind him is the wall beside him'
    faces = _to_its_end(zone)
    assert all(abs(p[1] - round(p[1])) < 1e-6 for p in _rock_points(faces))
    assert all(max(p[1] for p in q) - min(p[1] for p in q) < 1e-6 for q in faces['lid']), 'a top that leans'
    assert not unshared(triangles(faces), (0.26, 0.26, 9.74, 7.74))
    assert not _over_the_line(zone, faces)


def test_a_cave_wall_stepping_one_cell_across_and_one_down_has_one_level_top_and_faces_that_join():
    """The checker's field: a wall one cell wide stepping one cell across, one down, four times (a guard: the stepping was never wrong)."""
    faces = _to_its_end(_cave('..........', '.##.......', '..##......', '...##.....', '....##....', '.....##...', '..........', '..........'))
    assert {round(p[1], 4) for q in faces['lid'] for p in q} == {1.0}, 'one level top'
    assert {round(p[1], 4) for left, right in faces['course_cave'] for p in (left[0], right[0])} == {0.0}
    assert {round(p[1], 4) for left, right in faces['course_cave'] for p in (left[-1], right[-1])} == {1.0}
    assert not unshared(triangles(faces), (0.26, 0.26, 9.74, 7.74)), 'faces that join'
    tops = triangles({'lid': faces['lid']})

    def covers(x, z):
        for tri in tops:
            turns = [(tri[(n + 1) % 3][0] - tri[n][0]) * (z - tri[n][2]) - (tri[(n + 1) % 3][2] - tri[n][2]) * (x - tri[n][0]) for n in range(3)]
            if all(t >= -1e-9 for t in turns) or all(t <= 1e-9 for t in turns):
                return True
        return False
    # each step is a bend that runs round (rule R, design 2.4, D-2312): its top lies 0.3 to 0.7 from the cell's inner corner, so the
    # point asked is the top's middle there, 0.5 from that corner, no longer the cell's middle (0.71 from it)
    r = 0.5 * math.sqrt(0.5)
    cells = ((1.5, 1.5), (2 + r, 2 - r), (3 - r, 2 + r), (3 + r, 3 - r), (4 - r, 3 + r), (4 + r, 4 - r), (5 - r, 4 + r), (5 + r, 5 - r), (6 - r, 5 + r), (6.5, 5.5))
    assert not [c for c in cells if not covers(*c)]

def test_three_heights_meeting_at_a_corner_leave_no_hole_in_the_low_rock(monkeypatch):
    """Sevault Canyon (7,57), Ruin Valley (21,14) (BUG-5e1a7b33): a step in a rock mass beside walked ground; the low flat's corner was drawn
    back along its neighbour's lean, away from the foot of the higher face beside it, and the sky showed through the triangle."""
    cells = ['##..', '##..', '##..']
    zone = dict(kind='route', cells=cells, walls=['rr  '] * 3, floor=['gggg'] * 3, floor_kinds={'g': 'grass'})
    heights = {(0, 0): (4.0, 'rock'), (1, 0): (2.0, 'grass'), (0, 1): (3.0, 'rock'), (1, 1): (3.0, 'rock'), (0, 2): (3.0, 'rock'), (1, 2): (3.0, 'rock')}
    half = {}
    for z in range(3):
        for x in range(4):
            h = heights.get((x, z), (2.0, 'grass'))
            for i in (2 * x, 2 * x + 1):
                half[i, 2 * z] = half[i, 2 * z + 1] = h
    monkeypatch.setattr(made_ground, 'surface', lambda z, t: dict(half))
    out = made_ground.faces(zone, {'r': 1.0})
    tris = [t for quads in out.values() for q in quads if len(q) >= 3 for t in (q[:3], (q[0], q[2], q[3]) if len(q) == 4 else None) if t]

    def covered(px, pz):
        for a, b, c in tris:
            d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
            if abs(d) < 1e-9:
                continue
            u = ((b[2] - c[2]) * (px - c[0]) + (c[0] - b[0]) * (pz - c[2])) / d
            v = ((c[2] - a[2]) * (px - c[0]) + (a[0] - c[0]) * (pz - c[2])) / d
            if u >= -1e-6 and v >= -1e-6 and u + v <= 1 + 1e-6:
                return True
        return False
    missed = [(x / 16, z / 16) for x in range(1, 32) for z in range(1, 48) if not covered(x / 16 + 0.001, z / 16 + 0.002)]
    assert not missed, missed[:6]


def test_the_end_under_the_edge_beside_a_drawn_back_crest_looks_at_the_gap(monkeypatch):
    """Tanoby Ruins by the shrine (BUG-5e1a7b33): the closing end stood with its back to whoever could see into the lean's gap."""
    cells = ['##', '##']
    zone = dict(kind='route', cells=cells, walls=['r?', 'rr'], floor=['gg', 'gg'], floor_kinds={'g': 'grass'})
    half = {}
    for z in range(2):
        for x, here in enumerate([(0.31, 'rock'), (1.31, 'grass' if z == 0 else 'rock')]):
            for i in (2 * x, 2 * x + 1):
                half[i, 2 * z] = half[i, 2 * z + 1] = here
    monkeypatch.setattr(made_ground, 'surface', lambda z, t: dict(half))
    out = made_ground.faces(zone, {'r': 1.0})
    ends = [q for quads in out.values() for q in quads if len(q) == 4 and {p[2] for p in q} == {1.0} and len({p[1] for p in q}) > 1]
    assert ends, 'the end is closed'
    for a, b, c, d in ends:
        u, v = [c[n] - a[n] for n in range(3)], [d[n] - b[n] for n in range(3)]
        assert u[0] * v[1] - u[1] * v[0] > 0, 'it looks south, at the run that was drawn back'


def test_a_bank_cut_over_water_stands_its_sides_down_to_the_water():
    """Route 12 (BUG-1f017983): the ledge left out over FireRed's water was a bare square hole with pale water far below."""
    def flat(x, z, y=0.5):
        a, b, c, d = (x, y, z), (x + 1, y, z), (x + 1, y, z + 1), (x, y, z + 1)
        return [[a, c, b], [a, d, c]]
    quads = made_ground.cut_faces(flat(1, 0), flat(0, 0) + flat(2, 0), -0.6)
    assert len(quads) == 2, 'one side under each edge the cut shares with kept ground; its open ends stand none'
    for q in quads:
        assert {p[1] for p in q} == {-0.7, 0.5}
        u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
        facing = u[1] * v[2] - u[2] * v[1]
        assert facing > 0 if q[0][0] == 1 else facing < 0, 'it looks over the water'
    assert made_ground.cut_faces(flat(1, 0), [], -0.6) == []


def test_blank_cells_of_a_cave_are_no_ground_and_its_rock_comes_down_to_them():
    zone = {'kind': 'cave', 'width': 4, 'height': 3, 'cells': ['....', '.# .', '....'], 'walls': ['    ', ' r  ', '    ']}
    half = made_ground.surface(zone, {'r': 2.0})
    cells = {(i // 2, j // 2) for i, j in half}
    assert len(cells) == 11 and (2, 1) not in cells
    faces = made_ground.faces(zone, {'r': 2.0})
    points = {(x, z, y) for quads in faces.values() for quad in quads for x, y, z in quad}
    # on the rock's line beside the blank it stands no higher than the blank cell; its middle keeps the mass's height
    assert max(y for x, z, y in points if (x, z) == (2.0, 1.5)) == 0.0
    assert max(y for x, z, y in points if (x, z) == (1.5, 1.5)) == 2.0
    # a town's blank cells (the padding under its sea's reach) are ground as before
    assert (4, 2) in made_ground.surface(dict(zone, kind='town'), {'r': 2.0})


def triangles(shapes):
    """Every triangle of faces()' output; a course's two lines as the strip between them."""
    out = []
    for role, items in shapes.items():
        for it in items:
            if role.startswith(made_ground.COURSED):
                left, right = it
                m = n = 0
                while m < len(left) - 1 or n < len(right) - 1:
                    if n == len(right) - 1 or (m < len(left) - 1 and left[m + 1][1] <= right[n + 1][1]):
                        out.append((left[m], right[n], left[m + 1])); m += 1
                    else:
                        out.append((left[m], right[n], right[n + 1])); n += 1
            else:
                out.append((it[0], it[1], it[2]))
                if len(it) == 4 and it[3] != it[2]:
                    out.append((it[0], it[2], it[3]))
    area = lambda a, b, c: sum(x * x for x in ((b[1]-a[1])*(c[2]-a[2]) - (b[2]-a[2])*(c[1]-a[1]),
                                               (b[2]-a[2])*(c[0]-a[0]) - (b[0]-a[0])*(c[2]-a[2]),
                                               (b[0]-a[0])*(c[1]-a[1]) - (b[1]-a[1])*(c[0]-a[0])))
    return [t for t in out if area(*t) > 1e-12]


def unshared(tris, box):
    """The stretches of edge lines inside `box` (x0, z0, x1, z1) that are not run once each way. Edges are sorted by the
    straight line they lie on, so a long edge beside two short ones counts as shared."""
    lines = {}
    for a, b, c in tris:
        for p, q in ((a, b), (b, c), (c, a)):
            d = [q[i] - p[i] for i in range(3)]
            length = math.sqrt(sum(x * x for x in d))
            d, way = [x / length for x in d], 1
            if next(x for x in d if abs(x) > 1e-9) < 0:
                d, way = [-x for x in d], -1
            t0, t1 = (sum(e[i] * d[i] for i in range(3)) for e in (p, q))
            base = [p[i] - t0 * d[i] for i in range(3)]
            key = tuple(round(x, 4) + 0.0 for x in d + base)
            lines.setdefault(key, []).append((min(t0, t1), max(t0, t1), way, d, base))
    out = []
    for runs in lines.values():
        d, base = runs[0][3], runs[0][4]
        cuts = sorted({round(t, 5) for r in runs for t in r[:2]})
        for t0, t1 in zip(cuts, cuts[1:]):
            mid = (t0 + t1) / 2
            m = [base[i] + mid * d[i] for i in range(3)]
            if t1 - t0 < 1e-4 or not (box[0] < m[0] < box[2] and box[1] < m[2] < box[3]):
                continue
            there = [r[2] for r in runs if r[0] - 1e-6 <= mid <= r[1] + 1e-6]
            if there.count(1) != there.count(-1):
                out.append(tuple(round(x, 3) for x in m))
    return out

def block_field(monkeypatch, quarters, size=2):
    """A zone of four square blocks of `size` cells, NW, NE, SW, SE, each (height, role) or ('flight', height); its surface patched."""
    cells, walls, floor, heights, half = [], [], [], [], {}
    for z in range(2 * size):
        rows = ['', '', '', []]
        for x in range(2 * size):
            h, role = quarters[2 * (z >= size) + (x >= size)]
            flight = role == 'flight'
            if flight:      # the block's south row is a stair from the north row's height down a whole climb
                flight = z % size == size - 1
                h, role = (round(h - 0.5, 4) if flight else h), 'grass'
            rows[0] += '#' if role == 'rock' else '~' if role == 'bed' else '.'
            rows[1] += 'r' if role == 'rock' else ' '
            rows[2] += 'x' if flight else 's' if role == 'sand' else 't' if role == 'tall' else 'g'
            rows[3].append(round(h * 100))
            for i in (2 * x, 2 * x + 1):
                half[i, 2 * z] = half[i, 2 * z + 1] = (h, {'tall': 'grass'}.get(role, role))
        for into, row in zip((cells, walls, floor, heights), rows):
            into.append(row)
    zone = dict(kind='route', cells=cells, walls=walls, floor=floor, heights=heights,
                floor_kinds={'g': 'grass', 's': 'sand', 't': 'grass', 'x': 'stairs'})
    monkeypatch.setattr(made_ground, 'surface', lambda z, t: dict(half))
    return zone


def holes(zone, box, row=None):
    return unshared(triangles(made_ground.faces(zone, {'r': 1.0}, row)), box)


def test_every_edge_is_shared_on_any_heights(monkeypatch):
    chance = random.Random(1225)
    bad = []
    for n in range(200):
        step = 2 if n % 2 else 1
        water = chance.randrange(6) if n % 4 == 0 else None
        grass = n % 4 == 2
        cells, walls, floor, heights, half, block = [], [], [], [], {}, {}
        for z in range(6):
            rows = ['', '', '', []]
            for x in range(6):
                at_ = (x // step, z // step)
                if at_ not in block:
                    block[at_] = (chance.choice((1.0, 1.5, 2.0, 3.0, 3.0033)), 'grass' if grass and chance.random() < 0.4 else 'rock')
                h, role = (0.1, 'bed') if z == water else block[at_]
                rows[0] += '#' if role == 'rock' else '~' if role == 'bed' else '.'
                rows[1] += 'r' if role == 'rock' else ' '
                rows[2] += 'g'
                rows[3].append(round(h * 100))
                for i in (2 * x, 2 * x + 1):
                    half[i, 2 * z] = half[i, 2 * z + 1] = (h, role)
            for into, one in zip((cells, walls, floor, heights), rows):
                into.append(one)
        zone = dict(kind='route', cells=cells, walls=walls, floor=floor, heights=heights, floor_kinds={'g': 'grass'})
        monkeypatch.setattr(made_ground, 'surface', lambda z, t, half=half: dict(half))
        for row in (None, lambda role: 'cliff'):
            left = holes(zone, (0.76, 0.76, 5.24, 5.24), row)
            if left:
                bad.append((n, row is not None, left[:2]))
                break
    assert not bad, (len(bad), bad[:4])


def test_every_way_four_quarters_meet_is_shut(monkeypatch):
    bad = [''.join(map(str, four)) for four in itertools.product((1, 2, 3), repeat=4)
           if holes(block_field(monkeypatch, [(float(h), 'rock') for h in four]), (0.76, 0.76, 3.24, 3.24))]
    assert not bad, (len(bad), bad)


R, G, B = 'rock', 'grass', 'bed'
CORNERS = {      # NW, NE, SW, SE
    'ember_42_10': [(8.5, R), (7.5, R), (6.5, R), (7.5, R)],
    'ember_20_13': [(6.5033, G), (6.5, R), (4.3333, G), (6.5, R)],
    'sevault_5_57': [(3.31, R), (2.31, R), (4.31, R), (2.31, R)],
    'sevault_5_58': [(4.31, R), (2.31, R), (4.31, R), (4.31, R)],
    'ruin_21_13': [(1.31, R), (2.81, R), (0.81, G), (0.81, G)],
    'ruin_20_23': [(0.81, 'tall'), (0.1, B), (1.81, R), (0.1, B)],
    'ruin_20_25': [(1.81, R), (0.1, B), (0.81, G), (0.81, G)],
    'cape_16_26': [(4.31, R), (4.31, R), (1.1, B), (1.81, 'sand')],
    'bond_51_9': [(1.81, 'flight'), (1.81, R), (0.81, G), (0.81, G)],
}


@pytest.mark.parametrize('name', sorted(CORNERS))
def test_the_named_corners_are_shut(monkeypatch, name):
    for row in (None, lambda role: 'cliff'):
        left = holes(block_field(monkeypatch, CORNERS[name]), (0.76, 0.76, 3.24, 3.24), row)
        assert not left, (len(left), left[:6])

def test_every_edge_of_a_cave_s_rock_is_shared(monkeypatch):
    """Caves go through the same faces: a mass comes down to the lowest quarter round a point, and nothing round it stays open."""
    chance = random.Random(1225)
    bad = []
    for n in range(60):
        cells, walls, heights, half = [], [], [], {}
        block = {}
        for z in range(6):
            rows = ['', '', []]
            for x in range(6):
                at_ = (x // 2, z // 2)
                if at_ not in block:
                    block[at_] = chance.choice(((0.31, 'ground'), (1.31, 'ground'), (2.31, 'lid'), (3.31, 'lid'), (4.31, 'lid')))
                h, role = block[at_]
                rows[0] += '#' if role == 'lid' else '.'
                rows[1] += 'r' if role == 'lid' else ' '
                rows[2].append(round(h * 100))
                for i in (2 * x, 2 * x + 1):
                    half[i, 2 * z] = half[i, 2 * z + 1] = (h, role)
            for into, one in zip((cells, walls, heights), rows):
                into.append(one)
        zone = dict(zone='z', kind='cave', width=6, height=6, cells=cells, walls=walls, heights=heights)
        monkeypatch.setattr(made_ground, 'surface', lambda z, t, half=half: dict(half))
        left = holes(zone, (0.76, 0.76, 5.24, 5.24))
        if left:
            bad.append((n, left[:3]))
    assert not bad, (len(bad), bad[:4])


def test_a_flight_hands_the_rock_beside_it_the_height_of_the_walk_at_its_head():
    """Mt. Ember (20,13): a flight's middle is written in hundredths, so its middle and half its climb stood 0.0033 off the walk at its head,
    and the rock beside it stood a step under that walk."""
    zone = _cave('.#', '.#', '.#', '.#', '.#', heights=[[650, 0], [633, 0], [600, 0], [567, 0], [550, 0]], floor=['g ', 'x ', 'x ', 'x ', 'g '],
                 floor_kinds={'g': 'ground', 'x': 'stairs'})
    zone['kind'] = 'town'
    _, faces = made_ground.rock_field(zone)
    assert faces[1, 1][0] == 6.5


def test_a_bare_mass_south_of_a_walk_leaves_who_walks_there_seen_and_a_walked_one_stays():
    """Sevault Canyon and Two Island: rock two courses and more over a walk, south of it, hid who walked there."""
    half = {(i, j): (3.0, 'rock') for i in range(4) for j in range(2, 6)}
    zone = dict(kind='route', cells=['..', '##', '##', '..'], heights=[[0, 0], [0, 0], [0, 0], [0, 300]])
    got = made_ground.walk_seen(zone, dict(half))
    assert got[0, 2][0] == 1.5 and got[0, 4][0] == math.floor((1.5 + math.tan(math.radians(32))) * 100) / 100
    assert got[2, 2][0] == got[3, 4][0] == 3.0, 'walked on at that height behind: it is land'


def test_a_harbour_hall_s_cells_are_laid_as_pier_at_the_door_s_height():
    """The Sevii ferry house stood in the sea with no floor: its hall (FireRed's shut block) is a deck at the door cell's height."""
    zone = dict(zone='isle', kind='town', cells=['~...~', '~###~', '~~~~~'], walls=['     ', ' www ', '     '], floor=['ggggg', 'ggggg', 'ggggg'],
                floor_kinds={'g': 'grass'}, heights=[[0, 31, 31, 31, 0], [0, 0, 0, 0, 0], [0, 0, 0, 0, 0]],
                hall_deck=[[x, 1, 31] for x in (1, 2, 3)])
    half = made_ground.surface(made_ground.laid(zone), {})
    assert {half[i, j] for i in range(2, 8) for j in (2, 3)} == {(0.31, 'plank')}
    assert {half[i, j][1] for i in range(2, 8) for j in (4, 5)} == {'bed'}, 'the water south stays water'
    assert zone['cells'][1] == '~###~', 'the zone itself is not changed'


def test_two_places_that_share_one_deck_show_no_pier_wall_on_their_join():
    """One Island: the hall's deck lies half in the town and half in Treasure Beach: no wood wall stands across it."""
    def place(cells, row):
        return dict(zone='z', kind='town', cells=cells, walls=[' ' * 5] * 2, tops=[' ' * 5] * 2, floor=['ggggg'] * 2, floor_kinds={'g': 'grass'},
                    heights=[[0] * 5] * 2, hall_deck=[[x, row, 31] for x in (1, 2, 3)])
    for zone, edge in ((place(['~~~~~', '~###~'], 1), 2.0), (place(['~###~', '~~~~~'], 0), 0.0)):
        strips = made_ground.faces(made_ground.laid(zone), {}, lambda role: 'grass').get('pier', [])
        assert not [q for q in strips if all(abs(p[2] - edge) < 0.25 for p in q)], edge
        assert strips, 'the deck still has its wood toward the water'


def a_mass():
    """A mass of rock 4 by 4 with a flat top 2 by 2 (tiles at a top's four corners touch it by a corner alone): walks at 0 north, east and
    south, at 1.0 west, and a flight at the south-east corner."""
    cells = ['.......', '.####..', '.####..', '.####..', '.####..', '.......', '.......']
    heights = [[0] * 7 for _ in cells]
    for z in range(1, 5):
        heights[z][0] = 100
    floor = ['ggggggg'] * 7
    heights[3][5], heights[4][5] = 100, 50
    floor[4] = 'gggggxg'
    return dict(zone='z', kind='route', width=7, height=7, cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in row) for row in cells],
                tops=['       ', '       ', '  TT   ', '  TT   ', '       ', '       ', '       '], heights=heights, floor=floor,
                floor_kinds={'g': 'grass', 'x': 'stairs'})


def test_a_mass_a_stair_and_a_step_meet_whole():
    zone = a_mass()
    top, face = made_ground.rock_field(zone)
    high = max(top.values())
    assert not [c for c in [(1, 1), (4, 1), (1, 4), (4, 4)] if face[c][0] != high], 'a corner of the mass under its top'
    faces = made_ground.faces(zone, TOPS, lambda role: 'grass')
    assert not unshared(triangles(faces), (0.5, 0.5, 5.5, 5.5))
    wear = {role: (None, dict(whole=dict(a_profile(), material=0), half=None), 1.0) for role in faces if role.startswith('course_')}
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    for role, sides in faces.items():
        for side in sides if role.startswith('course_') else ():
            mesh = made_ground.model_of({role: [side]}, wear, donor)['meshes'][0]
            xs, zs = ([p[k] for line in side for p in line] for k in (0, 2))
            for p in struct.iter_unpack('<12f4B', mesh['data']):
                far = max(min(xs) - p[0] / 100, p[0] / 100 - max(xs), min(zs) - p[2] / 100, p[2] / 100 - max(zs), 0)
                assert far <= made_ground.LIP_BAND + 0.01, (side, far)


def test_a_cell_at_a_top_s_corner_stands_at_the_top():
    """Ruin Valley (20,12): FireRed draws a mass with top tiles and corner tiles; a corner cell touches no top by a side, took the walk
    beside it and left a notch 1.5 deep."""
    top, face = made_ground.rock_field(a_mass())
    assert face[4, 1] == (max(top.values()), 'rock')      # the north-east corner: walks at 0 lie on two sides of it


def test_a_lip_lies_on_a_level_crest_alone():
    """Ruin Valley (20..21, 10): where three heights meet, one line of a north side ends lower than the other; turned out by one height
    for both, its point was thrown a cell and more north, a sliver hanging over the grass."""
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    wear = {'course_grass': (None, dict(whole=dict(a_profile(), material=0), half=None), 1.0)}
    uneven = ([(1, 0.0, 2.0), (1, 1.0, 2.0)], [(0, 0.0, 2.0), (0, 0.6, 2.0)])
    mesh = made_ground.model_of({'course_grass': [uneven]}, wear, donor)['meshes'][0]
    assert min(p[2] / 100 for p in struct.iter_unpack('<12f4B', mesh['data'])) >= 2.0 - made_ground.LIP_BAND - 0.01


def test_the_ground_under_a_fall_is_a_bed_under_the_water_s_line():
    zone = dict(kind='town', cells=['...', '...', '...'], floor=['ggg', 'aaa', 'ggg'], floor_kinds={'g': 'grass', 'a': 'waterfall'},
                heights=[[300] * 3, [275] * 3, [250] * 3])
    half = made_ground.surface(zone, {})
    assert half[2, 2] == (round(2.875 - made_ground.BED, 4), 'waterfall')
    assert half[2, 3] == (round(2.625 - made_ground.BED, 4), 'waterfall')


def test_no_face_cell_stands_in_a_three_sided_hole_of_the_rock():
    """Sevault Canyon and Mt. Ember: a face cell took the walk's height two cells in from it while the mass on three sides stood a course or
    more over it: a dark square hole in the rock's top (BUG-5e1a7b8c)."""
    zone = rock_zone(['#####', '####.', '#####'], [[131, 131, 131, 131, 131], [131, 131, 131, 131, 131], [131, 131, 131, 131, 131]],
                     ['TT   ', 'TT   ', 'TT   '])
    tops, faces = made_ground.rock_field(zone)
    high = {**{c: v[0] for c, v in faces.items()}, **tops}
    holes = [c for c, h in high.items() if sum(high.get(n, h) >= h + 0.5 for n in ((c[0] + 1, c[1]), (c[0] - 1, c[1]), (c[0], c[1] + 1), (c[0], c[1] - 1))) >= 3]
    assert not holes, holes


def test_the_rock_behind_and_beside_a_cave_mouth_stands_as_tall_as_its_gate():
    """A gate stood before a ledge half its height: FireRed draws the hole in a rock face. The shut rock round the gate stands at its height,
    no deeper than the gate; a walked cell stays as it is, and so does rock that would hide one."""
    cells = ['.....'] + ['#####'] * 7 + ['##.##', '.....']
    zone = rock_zone(cells, [[31] * 5 for _ in cells])
    _, plain = made_ground.rock_field(zone)
    assert max(high for high, _ in plain.values()) < 1.0, 'a low step without the mouth'
    zone['mouths'] = [[2, 8]]
    tops, faces = made_ground.rock_field(zone)
    for cell in ((0, 6), (1, 6), (3, 6), (4, 6), (2, 5), (0, 5)):
        assert tops[cell] == round(0.31 + made_ground.GATE_ROCK, 4) and cell not in faces, cell
    assert (2, 8) not in tops and (2, 8) not in faces, 'the mouth itself is walked'
    assert [faces[2, v][0] for v in (7, 6)] == [0.31, 0.31] and (2, 7) not in tops, "the arch's two rows lie at its floor (test_gate_mouth_open.py)"
    assert (2, 4) not in tops, 'the mass is no deeper than the gate'
    near = ['.....'] * 3 + ['#####'] * 2 + ['##.##', '.....']
    zone = rock_zone(near, [[31] * 5 for _ in near])
    zone['mouths'] = [[2, 5]]
    tops, _ = made_ground.rock_field(zone)
    assert not tops, 'a walk just north of the mass would be hidden behind it'


def test_the_rock_beside_a_cave_gate_rises_though_its_door_row_is_laid_floor_under_the_gate():
    """Eight gates stood in rock 0.70 high: the door's row and the one north of it are floor under the gate's feet, and the rise walked its
    columns along the door's row, so only the door's own column went up."""
    cells = ['#########'] * 6 + ['#########', '.........', '.........', '.........']
    zone = rock_zone(cells, [[31] * 9 for _ in cells])
    zone['cells'] = [r if n != 7 else '.........' for n, r in enumerate(zone['cells'])]
    zone['mouths'] = [[4, 8]]
    tops, _ = made_ground.rock_field(zone)
    high = round(0.31 + made_ground.GATE_ROCK, 4)
    assert [tops.get((u, 6)) for u in (2, 3, 5)] == [high] * 3, 'the columns beside the door rise too'


def test_the_rock_by_a_cave_mouth_stays_under_the_gates_lid():
    """A rock top a little over the gate's roof showed through it as a square of dirt (Three Isle Port). The piece's top is 2.35 over its walk."""
    assert 2.0 < made_ground.GATE_ROCK < 2.35

def test_a_flight_with_a_shut_cell_at_one_end_climbs_as_the_column_beside_it():
    """One Island: a sign stone stands at the head of one column of the steps before the Center; that column climbed a whole step more than
    its neighbours and the flight split in two, with a green gap between (BUG-5e1a7bc1)."""
    zone = dict(cells=['..#.', '....', '....'], floor=['gg g', 'xxxg', 'gggg'], floor_kinds={'g': 'grass', 'x': 'stairs'},
                heights=[[131, 131, 131, 0], [106] * 4, [81] * 4])
    stairs = {(x, 1) for x in range(3)}
    assert [made_ground.stair_rise(zone, stairs, x, 1) for x in range(3)] == [0.5] * 3


def test_a_lawn_s_edge_of_rock_cells_and_walks_stands_one_way_and_a_tall_face_leans():
    """Two Island: the lawn's edge is walked cells and cells FireRed draws as rock, half a course over the lawn below; the rock ones leaned
    and the walked ones stood upright, so the edge was torn in short pieces with dark cuts between them (BUG-5e1a7bc1)."""
    zone = dict(kind='town', cells=['......', '..#...', '......', '......'], walls=['      ', '  r   ', '      ', '      '],
                floor=['gggggg'] * 4, floor_kinds={'g': 'grass'}, heights=[[81] * 6, [81] * 6, [31] * 6, [31] * 6])
    south = [s for s in made_ground.sides(zone, {}) if s['turn'] == 0 and abs(s['line'] - 2) < 0.01]
    assert south and {s['lean'] for s in south} == {0} and not any(s['rock'] for s in south), south
    tall = dict(zone, heights=[[181] * 6, [181] * 6, [31] * 6, [31] * 6])
    assert any(s['rock'] and s['lean'] > 0 for s in made_ground.sides(tall, {})), 'a cliff still slopes'


def test_a_ledge_that_runs_down_a_lawn_s_side_shows_from_play_s_view():
    """Two Island, Four Island, Water Path: FireRed's ledges run on down the side of a lawn; ours stood upright there, faces the camera sees
    edge on: a hair's line or nothing where the ledge is (BUG-5e1a7bc1)."""
    zone = dict(kind='town', cells=['..#..'] * 3, walls=['  r  '] * 3, floor=['ggggg'] * 3, floor_kinds={'g': 'grass'},
                heights=[[31, 31, 81, 81, 81]] * 3)
    side = [s for s in made_ground.sides(zone, {}) if s['turn'] in (90, 270) and abs(s['line'] - 2) < 0.01]
    assert side and all(s['rock'] and s['lean'] >= 0.2 for s in side), side


def test_the_corner_of_a_ledge_is_no_pit():
    """Two Island (18,10): the cell where the ledge turns lay at the lawn below, a square pit in the corner of the lawn above (BUG-5e1a7bc1)."""
    zone = dict(kind='town', cells=['.#..', '.##.', '....'], walls=[' r  ', ' rr ', '    '], heights=[[31, 81, 81, 81], [31, 31, 81, 81], [31] * 4])
    assert made_ground.laid(zone)['heights'][1][1] == 81
    stands = dict(zone, floor=['gggg'] * 3, floor_kinds={'g': 'grass'})
    _, faces = made_ground.rock_field(made_ground.laid(stands))
    assert faces[1, 1][0] == 0.81, 'and its face is drawn that high: the side run is one wall'
    flat = dict(zone, heights=[[31, 181, 181, 181], [31, 31, 181, 181], [31] * 4])
    assert made_ground.laid(flat)['heights'][1][1] == 31, 'a cliff\'s foot is no ledge\'s corner'


def test_the_rock_beside_a_flight_wears_the_ground_of_the_walk_at_its_head():
    """Kindle Road's long stair leaves bare rock: the faces beside it wore the zone's lawn, green shelves cutting across the flight."""
    zone = dict(kind='route', cells=['#.#', '#.#', '#.#', '...'], walls=['r r', 'r r', 'r r', '   '],
                floor=[' r ', ' x ', ' x ', 'sss'], floor_kinds={'r': 'rock', 'x': 'stairs', 's': 'sand', 'g': 'grass'},
                heights=[[181] * 3, [181, 131, 181], [181, 56, 181], [31] * 3])
    _, faced = made_ground.rock_field(zone)
    assert faced and {kind for _, kind in faced.values()} <= {'rock', 'sand'}, faced


def test_a_shut_cell_on_a_beach_is_sand_and_on_a_lawn_stays_lawn():
    """BUG-5e1a7bd1: a strip of lawn under a fence by the sea, a lawn square under a sign stone on sand."""
    zone = dict(zone='x', kind='town', cells=['...', '.#.', '~#~', '...', '.#.'], walls=['   ', ' f ', ' f ', '   ', ' f '],
                floor=['sss', 's s', '   ', 'ggg', 'g g'], floor_kinds={'s': 'sand', 'g': 'grass'})
    assert made_ground.laid(zone)['floor'] == ['sss', 'sss', '   ', 'ggg', 'g g']
    mixed = dict(zone, floor=['sss', 'g s', '   ', 'ggg', 'g g'])
    assert made_ground.laid(mixed)['floor'][1] == 'g s', 'two grounds round it: as before'
    assert made_ground.laid(dict(zone, kind='cave'))['floor'] == zone['floor'], 'a cave keeps its own'
    gate = made_ground.laid(zone, under=[(1, 1)])
    assert (gate['cells'][1], gate['floor'][1]) == ('...', 'sss'), 'under a gate too'



def test_a_made_beach_s_fence_sign_and_ledge_top_are_drawn_on_its_sand_and_rock():
    """Three Isle Port's fence by the sea, Kindle Road's sign stone, Mt. Ember's jump ledge: each still wore a strip of lawn, since a shut
    cell was drawn with the zone's plain ground whatever it stood on, the sea's cells counted as a second ground, and a ledge's own cell
    came with the grass letter (BUG-5e1a7bd1)."""
    zone = dict(zone='x', kind='route', width=4, height=4,
                cells=['...~', '.#.~', '.#.~', '...~'], walls=['    ', ' s  ', ' f  ', '    '],
                floor=['sssg', 's sg', 's sg', 'sssg'], floor_kinds={'s': 'sand', 'g': 'grass'}, heights=[[31] * 4 for _ in range(4)])
    drawn = lambda z: {role for role, high in ((r, h) for h, r in made_ground.surface(made_ground.laid(z), {}).values()) if role != 'bed'}
    assert drawn(zone) == {'sand'}, 'the sign, the fence, and no grass from the water beside them'
    ledge = dict(zone, cells=['.....', 'vvvv>', '.....'], walls=['     '] * 3, floor=['rrrrr', 'ggggg', 'rrrrr'],
                 floor_kinds={'r': 'rock', 'g': 'grass'}, heights=[[81] * 5, [56] * 5, [31] * 5], width=5, height=3)
    assert drawn(ledge) == {'rock'}, 'a ledge on rock is rock on top'
    meadow = dict(ledge, floor=['rrrrr', 'ggggg', 'ggggg'])
    assert drawn(meadow) == {'rock', 'grass'}, 'a ledge between two grounds keeps its own'
    lawn = dict(zone, floor=['gggg', 'g gg', 'g gg', 'gggg'])
    assert drawn(lawn) == {'grass'}


def test_a_rock_cell_no_walk_touches_is_drawn_as_rock_not_as_the_beach():
    """Navel Rock: FireRed draws tall rock both sides of the way to the gate; the cells no walk touches were laid as sand level with a walk
    and the player met a wall he could not see (BUG-5e1a7bd7)."""
    zone = dict(zone='x', kind='route', width=5, height=4, cells=['.....', '###..', '###..', '###..'], walls=['     ', 'rrr  ', 'rrr  ', 'rrr  '],
                floor=['sssss', '   ss', '   ss', '   ss'], floor_kinds={'s': 'sand'}, heights=[[81] * 5] + [[31] * 5 for _ in range(3)])
    tops, faces = made_ground.rock_field(zone)
    inner, edge = [(0, 2), (1, 2), (0, 3), (1, 3)], (2, 2)
    assert [faces[c][1] for c in inner] == ['rock'] * 4, 'the cells no walk touches'
    # the one a walk touches is seen: with higher rock behind it rises as the cliff (FireRed draws cliff there: Navel Rock (12,6), (12,7));
    # before, it lay flat under a loose rock: seen either way, now as FireRed draws it
    assert faces[edge] == (faces[1, 2][0], 'rock') and faces[edge][0] > 0.81 + 0.5
    assert faces[2, 1] == (0.81, 'sand'), 'a sand-faced cell a walk touches and that does not rise keeps its sand'
    lawn = dict(zone, floor=['ggggg'] + ['   gg'] * 3, floor_kinds={'g': 'grass'})
    assert made_ground.rock_field(lawn)[1][0, 3][1] == 'grass', 'a lawn carried over rock is as before'


def test_two_columns_of_one_flight_climb_alike_where_the_ground_at_one_foot_lies_lower():
    """Four Island (33,26): the sand south of one column lay at the water's height, that column climbed nearly a cell to its neighbour's half
    and the flight stood as two halves at two heights (BUG-5e1a7bc1)."""
    zone = dict(cells=['..', '..', '..'], floor=['gg', 'xx', 'gs'], floor_kinds={'g': 'grass', 'x': 'stairs', 's': 'sand'},
                heights=[[81, 81], [56, 56], [31, -9]], kind='route')
    stairs = {(0, 1), (1, 1)}
    assert [made_ground.stair_rise(zone, stairs, x, 1) for x in (0, 1)] == [0.5, 0.5]


def test_the_inside_of_a_shut_mass_takes_the_sand_two_cells_off_and_no_lawn():
    """Navel Rock, right of the gate: a shut cell with only shut cells round it wore the zone's lawn, a band along the rock's foot
    (BUG-5e1a7bd1)."""
    zone = dict(zone='x', kind='route', cells=['.##'] * 3, walls=['   '] * 3, floor=['s  '] * 3, floor_kinds={'s': 'sand', 'g': 'grass'})
    assert made_ground.laid(zone)['floor'] == ['sss'] * 3
    lawn = dict(zone, cells=['.##.'] * 3, walls=['    '] * 3, floor=['s  g'] * 3)
    assert made_ground.laid(lawn)['floor'] == ['ss g'] * 3, 'the cell beside the lawn stays lawn'


def test_a_rock_lip_over_lower_ground_stands_no_higher_than_the_way_beside_it():
    """BUG-5e1a7c45: a shut column with the way on one side and water on the other is FireRed's cliff falling away, top level with the walk.
    The sand walk at its foot raised it a man high (stood_up's rock "behind" lay along the lip), a ridge on the way."""
    way = dict(zone='x', kind='route', cells=['~#.#~'] * 3 + ['~...~'], walls=[' r r '] * 3 + ['     '], floor=['  s  '] * 3 + [' sss '],
               floor_kinds={'s': 'sand'}, heights=[[0, 81, 81, 81, 0]] * 4)
    _, faces = made_ground.rock_field(way)
    assert {(x, z): faces[x, z] for x in (1, 3) for z in range(3)} == {(x, z): (0.81, 'rock') for x in (1, 3) for z in range(3)}, \
        'level with the way, its own rock ground: in the way s sand it read as open'
    rows = [dict(cell=[x, z], what='wall') for x in (1, 3) for z in range(3)]
    # no boulder, no block: nothing stands above the way
    assert make_zone.made_blocked(rows, way, object(), print)[0] == []


def test_safari_zone_east_s_west_cliff_lies_level_with_its_way():
    """The place's own rows, x 32 to 40, z 16 to 24 (cell (4, z) here is (36, 16 + z) there): no ridge at (36,20 to 22)."""
    east = dict(zone='safari_zone_east', kind='route', floor_kinds={'g': 'grass', 't': 'tallgrass', 's': 'sand', 'p': 'path', 'x': 'stairs'},
                cells=['~~~~.....', '~~#......', '~~#......', '~~###..#.', '~~~~#..#.', '~~~~#..#.', '....#..#.', '.......#.', '.......#.'],
                walls=['         ', '  r      ', '  r      ', '  rrr  r ', '    r  r ', '    r  r ', '    r  r ', '       r ', '       r '],
                floor=['ggggppppp', 'gg pppppp', 'gg pppppp', 'gg   pp x', 'gggg pp p', 'gggg pp p', 'gggg pp p', 'ssssspp g', 'ppppppp t'],
                heights=[[0, 0, 0, 0, 31, 31, 31, 31, 31], [0, 0, 81, 81, 81, 81, 81, 81, 81], [0, 0, 81, 81, 81, 81, 81, 81, 81], [0, 0, 81, 81, 81, 81, 81, 81, 56], [0, 0, 0, 0, 81, 81, 81, 81, 31], [0, 0, 0, 0, 81, 81, 81, 81, 31], [31, 31, 31, 31, 81, 81, 81, 81, 31], [81, 81, 81, 81, 81, 81, 81, 81, 31], [81, 81, 81, 81, 81, 81, 81, 81, 31]])
    _, faces = made_ground.rock_field(east)
    assert [faces[4, z] for z in (4, 5, 6)] == [(0.81, 'rock')] * 3, faces


def test_a_shut_mass_beside_a_sand_walk_stands_higher_than_the_walk():
    """Navel Rock: the shut ground beside the walk lay flat at its height and read as ground one can walk on (BUG-5e1a7bd7). A rock one
    cell deep is an edge and stays."""
    zone = dict(zone='x', kind='route', cells=['.##~'] * 3, walls=[' rr '] * 3, floor=['s  s'] * 3, floor_kinds={'s': 'sand', 'g': 'grass'},
                heights=[[81, 81, 81, 0]] * 3)
    _, faces = made_ground.rock_field(zone)
    assert [faces[1, 1][0], faces[2, 1][0]] == [1.81, 1.81]
    _, faces = made_ground.rock_field(dict(zone, cells=['.#~~'] * 3, walls=[' r  '] * 3))
    assert faces[1, 1][0] < 1.5, 'one deep: an edge'
    _, faces = made_ground.rock_field(dict(zone, floor=['g  g'] * 3))
    assert faces[1, 1][0] < 1.5, 'a lawn walk keeps its edge'


def test_a_gate_s_foot_on_a_beach_is_sand_though_one_lawn_cell_lies_two_off():
    """Three Isle Port (14,3), left of the gate: one lawn cell two off kept the shut cell at the gate's foot in lawn (BUG-5e1a7bc5)."""
    zone = dict(zone='x', kind='route', cells=['.####'] * 5, walls=['     '] * 5, floor=['g    ', 's    ', 's    ', 's    ', 's    '],
                floor_kinds={'s': 'sand', 'g': 'grass'})
    assert made_ground.laid(zone)['floor'][2][2] == 's'


@pytest.mark.parametrize('flank, face', [('east', 'north'), ('west', 'north'), ('east', 'south'), ('west', 'south')])
def test_the_rock_beside_a_way_has_one_even_side(flank, face):
    """BUG-5e1a7bee, seen wrong twice: a way's flank stood upright while the rock beside it on the same line leaned, and two upright
    three-cornered fins stood across the line, a sawtooth at the ladder's right. The way here is a ladder in open floor with rock beside it."""
    cells = ['######', '#...##', '#...##', '#...##', '######']
    way = [3, 2]
    if flank == 'west':
        cells = [r[::-1] for r in cells]
        way = [2, 2]
    zone = _cave(*cells, doors=[dict(cells=[way], face=face)])
    line = way[0] + (1 if flank == 'east' else 0)      # the way's side the rock is on
    got = made_ground.faces(zone, TOPS)
    fins = [q for quads in got.values() for q in quads
            if max(p[2] for p in q) - min(p[2] for p in q) < 1e-6 and max(p[1] for p in q) - min(p[1] for p in q) > 0.5
            and min(p[0] for p in q) >= line - 0.6 and max(p[0] for p in q) <= line + 0.6 and 1.4 < q[0][2] < 3.1]
    assert not fins, fins


@pytest.mark.parametrize('flank', ['east', 'west'])
def test_a_ladder_in_a_notch_has_no_fin_beside_it(flank):
    """Navel Rock's summit path 5F (BUG-5e1a7bee, the judge's second look): rock north, south and east of the ladder's cell, the floor west."""
    cells = ['#####', '#..##', '#..##', '#...#', '#####']
    way, line = [3, 3], 4
    if flank == 'west':
        cells, way, line = [r[::-1] for r in cells], [1, 3], 1
    got = made_ground.faces(_cave(*cells, doors=[dict(cells=[way], face='north')]), TOPS)
    fins = [q for quads in got.values() for q in quads
            if max(p[2] for p in q) - min(p[2] for p in q) < 1e-6 and max(p[1] for p in q) - min(p[1] for p in q) > 0.5
            and min(p[0] for p in q) >= line - 0.6 and max(p[0] for p in q) <= line + 0.6 and 3.4 < q[0][2] < 4.1]
    assert not fins, fins


def test_a_corner_read_once_is_the_corner_read_every_time(monkeypatch):
    """`faces` keeps each flat's corner once read (the second dress spent most of its time reading them again): a rocky zone of every side
    comes out the same as with every read made anew."""
    wide, down = 7, 6
    cells = [''.join('#' if (x * 5 + z * 3) % 7 < 2 else '.' for x in range(wide)) for z in range(down)]
    zone = dict(kind='cave', width=wide, height=down, cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells],
                heights=[[100 * ((x // 2 + z // 3) % 3) for x in range(wide)] for z in range(down)])
    kept = made_ground.faces(zone, {'r': 1.0})
    monkeypatch.setattr(made_ground, 'cache', lambda f: f)
    anew = made_ground.faces(zone, {'r': 1.0})
    assert kept == anew and kept.get('wall')


def test_two_rows_of_one_height_and_their_own_leans_leave_no_slit_on_a_shared_line():
    """FOUR ISLAND (38, 27) (BUG-5e1a7bc1): cliff01 and cliff04 share an upright line; their rows stand at the same heights and are drawn back
    by their own amounts (37.79 and 37.90 two thirds up), and the sky showed between them. Such a line stays straight for both."""
    line = lambda z: [(38.0, 0.31, z), (37.75, 0.81, z)]
    wear = {role: (None, dict(whole=None, half=dict(a_profile(0.5, backs=backs, ups=(0.0, 0.34, 0.7, 1.0)), material=0)), 1.0)
            for role, backs in (('course_cliff01', (0.0, 0.053, 0.105, 0.25)), ('course_cliff04', (0.0, 0.068, 0.209, 0.25)))}
    mesh = made_ground.course_mesh({'course_cliff01': [(line(26.5), line(27.0))], 'course_cliff04': [(line(27.0), line(27.5))]}, wear)
    across = {}
    for p in struct.iter_unpack('<12f4B', mesh['data']):
        if abs(p[2] / made_ground.UNITS - 27.0) < 1e-3:
            across.setdefault(round(p[1] / made_ground.UNITS, 3), set()).add(round(p[0] / made_ground.UNITS, 3))
    assert len(across) >= 4 and all(len(x) == 1 for x in across.values()), across


def caps_of(zone):
    return [s for role, sides in made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass').items() if role.startswith('course_') for s in sides
            if s[0][0] == s[1][0]]      # a cap's two lines start at one point


def mt_ember_corner():
    """Mt. Ember (41,40): four blocks round one point, 1.0 north-west, 4.0 north-east, 1.0 south-west, 0.0 south-east (tall-corners design, 12-28)."""
    return rock_zone(['##..', '##..', '....', '....'], [[100, 100, 400, 400], [100, 100, 400, 400], [100, 100, 0, 0], [100, 100, 0, 0]])


def a_corner_on_one_line():
    """Mt. Ember (21,35): a ramp's corner whose cap has its three points on one upright line."""
    zone = rock_zone(['....', '..##', '..#.', '..#.'], [[300] * 4, [262, 262, 300, 300], [188, 188, 250, 250], [150, 150, 250, 250]])
    return dict(zone, walls=['    ', '  rr', '  r ', '  r '], floor=['rrrr', 'xx  ', 'xx r', 'gg g'], floor_kinds={'g': 'grass', 'r': 'rock', 'x': 'stairs'})


def low_corner():
    """mt_ember_corner() with its tall block 1.4 cells high: a corner that stays a cap."""
    return rock_zone(['##..', '##..', '....', '....'], [[100, 100, 140, 140], [100, 100, 140, 140], [100, 100, 0, 0], [100, 100, 0, 0]])


def test_a_cap_s_two_lines_end_in_one_top():
    """BUG-5e1a7bc1: Mt. Ember (41,40): a cap with lines climbing 1 and 4 cells ran every row slanted from one to the other: thin brown boards."""
    caps = caps_of(low_corner())
    assert caps and all(abs(left[-1][1] - right[-1][1]) < 1e-3 for left, right in caps), caps


def test_a_cap_of_no_area_is_no_piece():
    """Mt. Ember (43,39) and (21,35): a cap whose points lie on one line is no face."""
    for left, right in caps_of(a_corner_on_one_line()):
        a, b, c = left[0], left[-1], right[-1]
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        assert sum((u[i - 2] * v[i - 1] - u[i - 1] * v[i - 2]) ** 2 for i in range(3)) > 1e-8 or len(left) > 2 or len(right) > 2, (left, right)


def test_a_cap_s_rows_lie_level():
    assert caps_of(low_corner())
    for left, right in caps_of(low_corner()):
        courses = [a_profile()] * int(round(max(left[-1][1] - left[0][1], right[-1][1] - right[0][1])))
        for band in made_ground.banded(left, right, courses):
            assert len({round(p[1], 3) for p in band['points']}) <= 2, band['points']


def test_a_cap_and_the_side_beside_it_share_every_row_point():
    """The cap's lower line goes on along the next side's own end line: unlike rows on it left a slit, so both take every point of either."""
    cap = ([(2.0, 0.0, 2.0), (2.0, 4.0, 1.5)], [(2.0, 0.0, 2.0), (2.5, 1.0, 1.9), (2.0, 4.0, 1.5)])
    side = ([(2.5, 1.0, 1.9), (2.0, 4.0, 1.5)], [(3.0, 1.0, 1.9), (2.5, 4.0, 1.5)])
    other = dict(backs=(0.0, 0.02, 0.2, 0.3, 0.45, 0.5), ups=(0.0, 0.25, 0.5, 0.7, 0.9, 1.0))
    wear = {role: (None, dict(whole=dict(a_profile(**kw), material=n), half=dict(a_profile(*HALF_ROWS), material=n)), 1.0)
            for n, (role, kw) in enumerate((('course_cap', {}), ('course_side', other)))}
    mesh = made_ground.course_mesh({'course_cap': [cap], 'course_side': [side]}, wear)
    points = list(struct.iter_unpack('<12f4B', mesh['data']))

    def on(material):
        got = set()
        for i in next(p['faces'] for p in mesh['polys'] if p['material'] == material):
            x, y, z = (points[i][k] / made_ground.UNITS for k in range(3))
            if y >= 1 - 1e-3 and abs(x - (2.5 - (y - 1) / 6)) < 2e-3 and abs(z - (1.9 - (y - 1) * 0.4 / 3)) < 2e-3:
                got.add(round(y, 2))
        return got
    assert on(0) == on(1) and len(on(1)) > 3, (sorted(on(0)), sorted(on(1)))


def test_a_cap_s_picture_runs_along_it():
    """A cap in a plane x = const had one column of its picture over its whole width: a plain strip."""
    cap = ([(3.0, 0.0, 2.0), (3.0, 4.0, 1.5)], [(3.0, 0.0, 2.0), (3.0, 4.0, 2.0)])
    wear = {'course_grass': (None, dict(whole=dict(a_profile(), material=0), half=dict(a_profile(*HALF_ROWS), material=0)), 1.0)}
    mesh = made_ground.course_mesh({'course_grass': [cap]}, wear)
    top = [p for p in struct.iter_unpack('<12f4B', mesh['data']) if abs(p[1] / made_ground.UNITS - 4.0) < 1e-3]
    assert len({round(p[8], 4) for p in top}) > 1, top


def rim_map(path_rows=5):
    """A route 6 by 5, all walked, lawn but a path two cells wide, a cell of sand beside it and one cell of lawn a step up."""
    floor = [''.join('p' if x in (2, 3) and z < path_rows else 's' if (x, z) == (4, 2) else 'g' for x in range(6)) for z in range(5)]
    return dict(zone='z', kind='route', cells=['......'] * 5, floor=floor, floor_kinds={'g': 'grass', 'p': 'path', 's': 'sand'},
                heights=[[50 if (x, z) == (1, 3) else 0 for x in range(6)] for z in range(5)])


def test_a_path_s_outline_against_lawn_is_named():
    rim = made_ground.path_rim(made_ground.surface(made_ground.laid(rim_map()), {}))
    assert all((2.0, z / 2) in rim for z in range(6))
    assert all((4.0, z) in rim for z in (0.0, 0.5, 1.0, 1.5, 2.0, 3.0, 3.5, 4.0, 4.5, 5.0))
    assert not any((3.0, z / 2) in rim for z in range(11)), "the path's own middle line"
    assert (4.0, 2.5) not in rim and (2.0, 3.5) not in rim, 'sand beside, and a step beside'
    assert (1.0, 1.0) not in rim


def rim_model(zone):
    """[(soiled, [(x, z, blend row, blend column) of a face's two triangles])], as model_of stores them."""
    shapes = {role: quads for role, quads in made_ground.faces(zone, {}).items() if role != 'wall'}
    rows = {3: [(0.5, 0.0, 0.0), (0.0, 0.5, 0.0)], 5: [(0.0, 0.0, 0.1), (0.0, 0.0, 0.5)]}
    wear = {role: (0, made_land.soil_rows(rows) if role == 'path' else rows, 0.5) for role in shapes}
    model = made_ground.model_of(shapes, wear, dict(textures=[], materials=[]), rim=made_ground.path_rim(made_ground.surface(made_ground.laid(zone), {})))
    out = []
    for mesh in model['meshes']:
        kinds = [a['type'] for a in mesh['attrs'] if a['fmt'] == 0][2:]
        soiled = any(a['type'] == 7 for a in mesh['attrs'])
        size = 4 * (6 + 2 * len(kinds) + soiled)
        for poly in mesh['polys']:
            for n in range(0, len(poly['faces']), 6):
                corners = []
                for i in poly['faces'][n:n + 6]:
                    v = struct.unpack_from('<%df' % (6 + 2 * len(kinds)), mesh['data'], i * size)
                    corners.append((v[0] / made_ground.UNITS, v[2] / made_ground.UNITS, round(v[6 + 2 * kinds.index(5) + 1], 4), v[6 + 2 * kinds.index(5)]))
                out.append((soiled, corners))
    return out


def rim_far(x, z, lines):
    """How far (x, z) lies from the nearest of the path's outline pieces."""
    def one(a, b):
        ux, uz = b[0] - a[0], b[1] - a[1]
        t = max(0.0, min(1.0, ((x - a[0]) * ux + (z - a[1]) * uz) / (ux * ux + uz * uz)))
        return math.hypot(x - a[0] - t * ux, z - a[1] - t * uz)
    return min(one(a, b) for a, b in lines)


def test_the_made_ground_s_path_meets_lawn_through_a_hand_wide_leaf_band():
    """BUG-5e1a7c21: the rim's corners ran the picture by the map's own x or z and the inner ones stood at 0.12, so a half cell swept the
    picture five to eight times over: thin lines of brown and green beside every path, and a see-through slant at a lane's end."""
    assert made_land.RIM == 0.06 and made_land.RIM_WIDE <= 0.21
    soil, leaf, grass = (round(1.0 - row, 4) for row in (made_land.MASK_SOIL, made_land.RIM, made_land.MASK_GRASS))
    for zone in (rim_map(), rim_map(3)):
        rim = made_ground.path_rim(made_ground.surface(made_ground.laid(zone), {}))
        rimmed, every = 0, []
        for soiled, corners in rim_model(zone):
            if not soiled:
                assert all(v[2] == 0.5 for v in corners)
                continue
            every += corners
            if all(v[2] == soil for v in corners):
                continue
            rimmed += 1
            # across the piece the picture's column moves no further than the piece is wide: never a sweep
            assert max(v[3] for v in corners) - min(v[3] for v in corners) <= made_land.MASK_ALONG + 1e-6, [tuple(round(c, 3) for c in v) for v in corners]
            wide = min(max(v[i] for v in corners) - min(v[i] for v in corners) for i in (0, 1))
            assert wide <= made_land.RIM_WIDE + 1e-6, corners
            assert all(grass - 1e-6 <= v[2] <= soil + 1e-6 for v in corners), corners
            assert len({v[2] for v in corners}) > 1 or corners[0][2] == grass, 'a flat piece half seen'
        assert rimmed
        # on the outline the leaf row, a hand's breadth inside it the soil whole
        assert all(v[2] in (leaf, grass) for v in every if (v[0], v[1]) in rim)
        assert any(v[2] == leaf for v in every)
        lines = [(a, b) for a in rim for b in rim if a < b and math.dist(a, b) <= 1.5 and (a[0] == b[0] or a[1] == b[1] or abs(a[0] - b[0]) == abs(a[1] - b[1]))]      # sides and slants
        assert all(v[2] in (soil, grass) for v in every if rim_far(v[0], v[1], lines) > 0.36), 'clear soil inside the band, lawn past a slant'


def test_nothing_stands_above_a_flight_s_sides():
    """BUG-5e1a7c08: Mt. Ember (29,12): the rock beside a flight took the height of the top beyond it, a course over the flight's head: the
    head was a notch with a dark floor and the notch's sides stood up as two thin boards. The rock beside a flight and its head stands no
    higher than the head."""
    zone = dict(kind='route', cells=['.....', '##.##', '##.##', '.....'], walls=['     ', 'rr rr', 'rr rr', '     '], tops=['     ', 'T   T', 'T   T', '     '],
                floor=['ggggg', '  g  ', '  x  ', 'ggggg'], floor_kinds={'g': 'ground', 'x': 'stairs'},
                heights=[[100] * 5, [100] * 5, [100, 100, 50, 100, 100], [0] * 5])
    half = made_ground.surface(zone, {'r': 1.0})
    beside = [half[i, j][0] for x in (1, 3) for z in (1, 2) for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1)]
    assert max(beside) <= 1.0, sorted(set(beside))


def test_a_path_s_corner_is_rounded_not_cut_across_the_cell():
    """Let's Go's way ends square with rounded corners (reference 124): the chamfer cut half of the whole cell away."""
    grass, leaf, soil = (round(1.0 - row, 4) for row in (made_land.MASK_GRASS, made_land.RIM, made_land.MASK_SOIL))
    q = [(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 0.0, 0.0)]
    at = {(round(p[0], 3), round(p[2], 3)): round(row, 4) for piece, band in made_ground.rim_pieces(q, [True, True, False, True])
          for p, row in zip(piece, band)}      # inner corner (1, 1): the outline runs x 0 and z 0
    assert at[0.0, 0.0] == grass, 'the very corner is lawn'
    assert at[0.0, 1.0] == leaf and at[1.0, 0.0] == leaf, 'the sides keep their outline'
    assert min(row for (x, z), row in at.items() if x >= 0.4 and z >= 0.4) == soil, 'whole soil well inside: no slant across the cell'


def test_the_box_of_two_grounds_is_round_what_only_one_has():
    """BUG-5e1a7bc1: a shut way's two grounds part only inside the smallest half-cell box round every face they do not share, and half a
    cell more."""
    quad = lambda x, z, y=0.0: [(x, y, z), (x, y, z + .5), (x + .5, y, z + .5), (x + .5, y, z)]
    a = {'ground': [quad(0, 0), quad(4, 2), quad(6, 6)], 'course_r': [([(2, 0, 2), (2, 1, 2)], [(2.5, 0, 2), (2.5, 1, 2)])]}
    b = {'ground': [quad(0, 0), quad(4, 2, 1.0), quad(6, 6)]}
    assert made_ground.unlike_box(a, b) == (1.5, 5.0, 1.5, 3.0)
    assert made_ground.unlike_box(a, dict(a)) is None


def beach_map():
    """A route: lawn, a patch of sand against it, and a second patch of sand past a path that meets no lawn."""
    floor = ['gggppsp', 'gssppsp', 'gssppsp', 'gggppsp']
    return dict(zone='z', kind='route', cells=['.......'] * 4, floor=floor, floor_kinds={'g': 'grass', 'p': 'path', 's': 'sand'}, heights=[[0] * 7] * 4)


def test_sand_that_meets_lawn_is_a_beach_with_a_rim():
    """Bond Bridge: the pale sand ended against the lawn in square corners with no edge (BUG-5e1a7c26)."""
    half = made_ground.surface(made_ground.laid(beach_map()), {})
    beach = made_ground.beaches(half)
    assert beach == {(i, j) for i in range(2, 6) for j in range(2, 6)}, 'the patch against lawn whole, the other none'
    rim = made_ground.path_rim(half, beach)
    assert (1.0, 2.0) in rim and (3.0, 2.0) not in rim and (6.0, 2.0) not in rim, 'against the lawn, not against the path'
    shapes = made_ground.faces(made_ground.laid(beach_map()), {})
    made = made_ground.beach_faces(shapes, beach)
    area = lambda quads: sum((max(p[0] for p in q) - min(p[0] for p in q)) * (max(p[2] for p in q) - min(p[2] for p in q)) for q in quads)
    assert round(area(made['beach']), 4) == 4.0 and round(area(made['sand']), 4) == 4.0
    assert set(made) == set(shapes) | {'beach'} and area(shapes['sand']) == 8.0, 'the faces handed in are left as they were'


def test_no_sand_at_all_leaves_the_faces_alone():
    shapes = {'grass': [[(0, 0, 0), (0, 0, 1), (1, 0, 1), (1, 0, 0)]]}
    assert made_ground.beach_faces(shapes, set()) == shapes


def test_a_town_and_a_route_wear_let_s_go_s_lawn_to_sand_material():
    with open(os.path.join(os.path.dirname(__file__), 'dress.json'), encoding='utf-8') as f:
        kinds = json.load(f)['kinds']
    for name in ('town', 'route'):
        assert kinds[name]['beach'] == {'from': 'road019', 'material': 'grass01_com_sand02_com'}, name


def test_path_cells_that_touch_are_one_piece_with_no_rim_between_them():
    """BUG-5e1a7c21, Memorial Pillar: two corners of a shared edge each touch lawn, and the edge was taken for outline: a ring one cell wide
    stood as separate squares, a strip of lawn between every two."""
    floor = ['ggggg', 'gpppg', 'gp gg'.replace(' ', 'g'), 'gpppg', 'ggggg']
    floor[2] = 'gpgpg'
    zone = dict(zone='z', kind='route', cells=['.....', '.....', '..#..', '.....', '.....'], floor=floor, floor_kinds={'g': 'grass', 'p': 'path'},
                heights=[[0] * 5 for _ in range(5)])
    soil = round(1.0 - made_land.MASK_SOIL, 4)
    every = [v for soiled, corners in rim_model(zone) if soiled for v in corners]
    shared = [(2.0, 1.5), (3.0, 1.5), (1.5, 2.0), (3.5, 2.0), (1.5, 3.0), (3.5, 3.0), (2.0, 3.5), (3.0, 3.5)]      # the ring's eight joints' middles
    for x, z in shared:
        rows = [v[2] for v in every if math.dist((v[0], v[1]), (x, z)) <= 0.13]
        assert rows and set(rows) == {soil}, ((x, z), sorted(set(rows)))


def test_the_memorial_pillar_s_ring_of_path_goes_on_through_the_pillar_s_corners():
    import added_cells
    """FireRed draws its sand on the pillar base's two walked corner tiles too (BUG-5e1a7c21)."""
    for metatile, kind in ((0x2C2, 'path'), (0x2CA, 'path'), (0x2C3, 'grass')):
        place = dict(behaviors=[0], cells=[metatile], tilesets=['primary/general', 'secondary/sevii_islands_45'])
        assert added_cells._ground(place, dict(width=1, kind='route'), 0, 0) == kind, hex(metatile)


def test_a_piece_on_one_foot_takes_its_picture_along_its_rows():
    """BUG-5e1a7bc1: Mt. Ember (45,38): a strip 0.25 wide that leans back 0.5 took its picture up its face: one column smeared over every row."""
    strip = ([(2.5, 1.0, 2.0), (2.25, 4.0, 1.5)], [(2.5, 1.0, 2.0), (2.5, 4.0, 1.5)])
    wear = {'course_grass': (None, dict(whole=dict(a_profile(), material=0), half=dict(a_profile(*HALF_ROWS), material=0)), 1.0)}
    mesh = made_ground.course_mesh({'course_grass': [strip]}, wear)
    top = [p for p in struct.iter_unpack('<12f4B', mesh['data']) if abs(p[1] / made_ground.UNITS - 4.0) < 1e-3]
    assert len({round(p[8], 4) for p in top}) > 1, top


def ember_field(monkeypatch):
    """Mt. Ember (41,40) as its surface stands: 1.0 north-west, 4.0 north-east, 1.0 south-west, 0.0 south-east, all rock."""
    return block_field(monkeypatch, [(1.0, 'rock'), (4.0, 'rock'), (1.0, 'rock'), (0.0, 'rock')])


def test_a_tall_corner_has_no_cap(monkeypatch):
    """BUG-5e1a7bc1: Mt. Ember (41,40) and (45,38): at a corner 1.5 cells tall or more the cap was a leaning board of its own."""
    assert caps_of(ember_field(monkeypatch)) == []


def test_at_a_tall_corner_the_ground_between_stands_on_the_corner_line(monkeypatch):
    built = made_ground.faces(ember_field(monkeypatch), {'r': 1.0}, lambda role: 'grass')
    flats = {p for role, quads in built.items() if not role.startswith('course_') for quad in quads for p in quad if abs(p[1] - 1.0) < 1e-3}
    crests = {line[-1] for role, sides in built.items() if role.startswith('course_') for side in sides for line in side if abs(line[-1][1] - 4.0) < 1e-3}
    foot = (2.0, 0.0, 2.0)
    on = lambda p, c: all(abs(p[i] - (foot[i] + (c[i] - foot[i]) * 0.25)) < 2e-3 for i in (0, 2))
    assert any(on(p, c) for p in flats for c in crests if c != (2.0, 4.0, 2.0)), (sorted(flats), sorted(crests))


def test_no_tall_piece_stands_on_one_foot(monkeypatch):
    """The 256 fields of four blocks: a coursed piece whose two lines start at one point stands under 1.5 cells, but where the two
    highest blocks lie cornerwise; no edge is left without a partner."""
    bad, open_ = [], []
    for heights in itertools.product((0, 1, 2.5, 4), repeat=4):
        zone = block_field(monkeypatch, [(float(h), 'rock') for h in heights])
        top = max(heights)
        cornerwise = [n for n in range(4) if heights[n] == top] in ([0, 3], [1, 2])
        if not cornerwise:
            for left, right in caps_of(zone):
                a, b, c = left[0], left[-1], right[-1]
                u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
                area = sum((u[i - 2] * v[i - 1] - u[i - 1] * v[i - 2]) ** 2 for i in range(3))
                if max(b[1], c[1]) - a[1] >= 1.5 - 1e-3 and (area > 1e-8 or len(left) > 2 or len(right) > 2):
                    bad.append((heights, left, right))
        gaps = holes(zone, (0.5, 0.5, 3.5, 3.5), lambda role: 'grass')
        if gaps:
            open_.append((heights, gaps[:3]))
    assert not open_, (len(open_), open_[:5])
    assert not bad, (len(bad), bad[:3])


def test_a_tall_corner_loses_its_cap_though_the_ground_between_lies_near_the_top(monkeypatch):
    """BUG-5e1a7bc1: 3.0 between 4.0 and 0.0: measured from the lowest ground, not from the 3.0 itself (tall-corners design 2, section 8)."""
    zone = block_field(monkeypatch, [(3.0, 'rock'), (4.0, 'rock'), (3.0, 'rock'), (0.0, 'rock')])
    assert caps_of(zone) == []


def test_at_a_shore_the_ground_near_the_top_stands_on_the_corner_line(monkeypatch):
    """Rule F (D-2120): the sea's bed counts as the lowest ground, so 3.0 between 4.0 and the bed stands on the corner line and no cap leans."""
    zone = block_field(monkeypatch, [(3.0, 'rock'), (4.0, 'rock'), (3.0, 'rock'), (0.1, 'bed')])
    built = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')
    assert caps_of(zone) == []
    monkeypatch.setattr(made_ground, 'TALL', 99.0)
    assert made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass') != built



def test_a_crest_that_faces_north_wears_the_cliff_s_lit_rock_not_its_shaded_brow():
    """SAFARI ZONE EAST (36,16): the lip turned to the sky took the crest rows' shade and read as a dark ruled line (BUG-5e1a7c25)."""
    profile = a_profile()
    for row in profile['rows']:
        row['colour'] = (46, 122, 110, 255) if row['up'] > 0.8 else (255, 255, 255, 255)
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    wear = {'course_grass': (None, dict(whole=dict(profile, material=0), half=None), 1.0)}
    north = ([(1, 0.0, 2.0), (1, 1.0, 2.0)], [(0, 0.0, 2.0), (0, 1.0, 2.0)])
    mesh = made_ground.model_of({'course_grass': [north]}, wear, donor)['meshes'][0]
    lip = [p for p in struct.iter_unpack('<12f4B', mesh['data']) if p[2] / 100 < 1.95]
    assert lip and all(p[12] == 255 and p[13] == 255 for p in lip), {p[12:] for p in lip}


def test_the_lip_of_a_dirt_top_wears_no_grass_fringe():
    """SAFARI ZONE EAST's square grass tabs at the water: a path's north edge turned the cliff's grass fringe out over it (BUG-5e1a7c25)."""
    zone = dict(kind='route', cells=['...', '...'], heights=[[31] * 3, [81] * 3], walls=['   '] * 2, floor=['ggg', 'ppp'],
                floor_kinds=dict(g='grass', p='path'))
    sides = made_ground.faces(zone, {}, lambda role: 'grass')['course_grass']
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    wear = {'course_grass': (None, dict(whole=dict(fringed(1.0), material=0), half=dict(fringed(0.5), material=0)), 1.0)}
    mesh = made_ground.model_of({'course_grass': sides}, wear, donor)['meshes'][0]
    lip = [p for p in struct.iter_unpack('<12f4B', mesh['data']) if p[2] / 100 < 0.99]
    assert lip and all(round(p[10], 3) == -0.05 for p in lip), {round(p[10], 2) for p in lip}


def test_the_lip_of_a_rock_top_over_water_wears_no_grass_fringe():
    """SAFARI ZONE EAST (34..35,17): the raised ground's north edge over the water, its top the rock mass's brown, wore the cliff's grass
    fringe turned out on it: a dark olive bar ending in square steps (BUG-5e1a7c25)."""
    zone = dict(kind='route', cells=['~~~~~', '~~#..', '~~#..'], heights=[[0] * 5, [0, 0, 81, 81, 81], [0, 0, 81, 81, 81]],
                walls=['     ', '  r  ', '  r  '], floor=['ggggg', 'gg pp', 'gg pp'], floor_kinds=dict(g='grass', p='path'))
    assert made_ground.surface(zone, {'r': 1.0})[4, 2][1] == 'rock'
    sides = made_ground.faces(zone, {'r': 1.0}, lambda role: 'grass')['course_grass']
    over = [s for s in sides if max(p[0] for p in s[0] + s[1]) <= 3.0 and all(abs(p[2] - 1) < 0.4 for p in s[0] + s[1])
            and math.dist(s[0][0], s[1][0]) > 0.1]
    assert over and all(isinstance(s, made_ground.DirtTop) for s in over), [type(s).__name__ for s in over]


def tall_on_one_foot(zone):
    """The caps of `zone` with an area that stand 1.5 cells or more over their one foot."""
    out = []
    for left, right in caps_of(zone):
        a, b, c = left[0], left[-1], right[-1]
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        area = sum((u[i - 2] * v[i - 1] - u[i - 1] * v[i - 2]) ** 2 for i in range(3))
        if max(b[1], c[1]) - a[1] >= 1.5 - 1e-3 and (area > 1e-8 or len(left) > 2 or len(right) > 2):
            out.append((left, right))
    return out


def test_at_a_shore_no_tall_piece_stands_on_one_foot(monkeypatch):
    """Tall-corners design 2, section 9, rule F (D-2120): the fields of four blocks with one or two the sea's bed, less those whose two tops
    or two beds lie cornerwise."""
    bad, open_ = [], []
    for beds in (c for n in (1, 2) for c in itertools.combinations(range(4), n)):
        if list(beds) in ([0, 3], [1, 2]):
            continue
        for heights in itertools.product((1.0, 2.0, 3.0, 4.0), repeat=4 - len(beds)):
            left_ = list(heights)
            quarters = [(0.1, B) if n in beds else (left_.pop(0), R) for n in range(4)]
            top = max(h for h, role in quarters if role == R)
            if [n for n in range(4) if quarters[n] == (top, R)] in ([0, 3], [1, 2]):
                continue
            zone = block_field(monkeypatch, quarters)
            if tall_on_one_foot(zone):
                bad.append(quarters)
            gaps = holes(zone, (0.5, 0.5, 3.5, 3.5), lambda role: 'grass')
            if gaps:
                open_.append((quarters, gaps[:3]))
    assert not open_, (len(open_), open_[:5])
    assert not bad, (len(bad), bad[:4])


def test_at_a_shore_step_the_faces_end_on_one_corner_edge():
    """Memorial Pillar's shape: the lawn between the sea's bed and the top ends on the line from the bed's point to the top's corner."""
    zone = a_lawn_beside_a_top_over_water()
    foot, top = (2.0, -0.4, 1.2), (2.5, 2.81, 0.5)
    assert not [c for c in caps_of(zone) if c[0][0] == foot]
    k = (1.81 - foot[1]) / (top[1] - foot[1])
    want = (round(foot[0] + (top[0] - foot[0]) * k, 4), 1.81, round(foot[2] + (top[2] - foot[2]) * k, 4))
    at = {p for side in lines_of(zone) for line in side if line[0] == foot for p in line if p[1] == 1.81}
    assert at and all(max(abs(a - b) for a, b in zip(p, want)) < 1e-2 for p in at), (at, want)


SHORE_CORNERS = {      # the made heights round two named points of the drawing
    'memorial_pillar_6_37': [(-0.4, B), (-0.4, B), (2.31, R), (1.31, G)],
    'cape_brink_15_26': [(3.31, G), (4.31, R), (1.1, B), (1.1, B)],
}


@pytest.mark.parametrize('name', sorted(SHORE_CORNERS))
def test_the_named_shore_corners_have_no_tall_piece_on_one_foot(monkeypatch, name):
    zone = block_field(monkeypatch, SHORE_CORNERS[name])
    assert not tall_on_one_foot(zone)
    assert not holes(zone, (0.5, 0.5, 3.5, 3.5), lambda role: 'grass')


def slanting(side):
    """A coast that runs cornerwise, land to the south-east (side 1) or south-west (-1), each step a cell of FireRed's slanting tile."""
    flip = (lambda row: row) if side == 1 else (lambda row: row[::-1])
    cells = [flip(row) for row in ('~~~~~#.', '~~~~#..', '~~~#...', '~~#....', '~#.....', '#......')]
    slants = [[5 - z if side == 1 else 1 + z, z, side] for z in range(6)]
    heights = [[0 if c == '~' else 181 for c in row] for row in cells]
    return {'kind': 'route', 'width': 7, 'height': 6, 'cells': cells, 'heights': heights,
            'walls': [''.join('r' if c == '#' else ' ' for c in row) for row in cells],
            'floor': [''.join('g' if c == '.' else ' ' for c in row) for row in cells], 'floor_kinds': {'g': 'grass'}, 'slants': slants}


@pytest.mark.parametrize('side', (1, -1))
def test_a_slanting_coast_is_one_slanting_line(side):
    """The cliff over the sea crosses each slant cell from corner to corner: no step of square corners, lawn behind the line, none before."""
    zone = made_water.under_rocks(slanting(side))
    faces = made_ground.faces(zone, {})
    across = (lambda x: x) if side == 1 else (lambda x: 7 - x)
    tops = {(across(p[0]), p[2]) for role, q in walls(faces) for p in q if abs(p[1] - 1.81) < 1e-6 and 0.9 < p[2] < 5.1 and 0.9 < across(p[0]) < 5.1}
    assert tops and all(abs(x + z - 6) < 1e-6 for x, z in tops), sorted(tops)
    lawn = lambda x, z: [q for quads in faces.values() for q in quads if all(abs(p[1] - 1.81) < 1e-6 for p in q)
                         and over({'here': [q]}, x, z)]
    for x, z in ((2.62, 3.6), (2.8, 3.35), (3.35, 2.8), (4.62, 1.55)):
        assert lawn(across(x), z), (x, z)
    for x, z in ((2.42, 3.4), (2.6, 3.25), (3.25, 2.6), (4.42, 1.45)):
        assert not lawn(across(x), z), (x, z)


def test_the_shut_cell_at_a_slanting_coast_s_edge_is_the_rim_of_rock_fire_red_draws():
    """BUG-5e1a7c46, Birth Island (23,11): the cell behind a slanting coast's cell is shut, level with the walk, and drew as open lawn;
    FireRed draws the cliff's rocky crest there, so he is stopped by something he can see."""
    cells = ['....#~', '...##~', '..##~~']
    zone = {'kind': 'route', 'width': 6, 'height': 3, 'cells': cells, 'heights': [[0 if c == '~' else 181 for c in row] for row in cells],
            'walls': [''.join('r' if c == '#' else ' ' for c in row) for row in cells],
            'floor': [''.join('g' if c == '.' else ' ' for c in row) for row in cells], 'floor_kinds': {'g': 'grass'},
            'slants': [[5, 0, -1], [5, 1, -1], [4, 2, -1]]}
    _, faces = made_ground.rock_field(made_water.under_rocks(zone))
    assert [faces[c] for c in ((4, 0), (4, 1), (3, 2))] == [(1.81, 'rock')] * 3, faces


def test_the_floor_round_a_flat_hole_is_its_neighbours_ground():
    """BUG-5e1a7c22: a hole FireRed draws in a floor got no floor tile, so the wall's mesh showed as a pale square round its soft edge."""
    for kind, letter in (('cave', 'c'), ('pale', 'e')):
        zone = _cave('.....', '.....', '.....', floor=[letter * 5, letter * 2 + 'o' + letter * 2, letter * 5], floor_kinds={letter: kind, 'o': 'pit'})
        half = made_ground.surface(zone, TOPS)
        assert {half[i, j][1] for i in (4, 5) for j in (2, 3)} == {kind}, kind


# BUG-5e1a7c22, BUG-5e1a7c2c: a ground a cave lays apart is the floor material's second ground with a soft band inside its own cells
def apart_floor_model(rows, floor=None, heights=None, role='pale'):
    """The made floor of a cave 7 by 7 whose letters are `rows` ('.' plain, 'p' the apart ground, '#' rock, 'o' a pit), as [(x, z, third u,
    third v)] a corner of each face of the apart ground; with the half cells."""
    zone = dict(kind='cave', cells=[''.join('#' if c == '#' else '.' for c in row) for row in rows],
                walls=[''.join('r' if c == '#' else ' ' for c in row) for row in rows],
                floor=[''.join(' ' if c == '#' else c for c in row) for row in rows], floor_kinds={'.': 'cave', 'p': role, 'o': 'pit'},
                heights=heights or [[0] * len(row) for row in rows])
    half = made_ground.surface(zone, {'r': 1.0})
    shapes = made_ground.faces(zone, {'r': 1.0})
    wear = {role: (0, made_land.apart_rows({3: [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0)]}), 0.25)}
    model = made_ground.model_of({role: shapes[role]}, wear, dict(textures=[], materials=[dict(name='floor')]),
                                 made_ground.apart_rim(half, (role,), {(x, z) for z, row in enumerate(rows) for x, c in enumerate(row) if c == 'o'}), made_land.CAVE_BAND)
    data = model['meshes'][0]['data']
    size = struct.calcsize('<6f2f2f4B')
    corners = [struct.unpack_from('<6f2f2f4B', data, n * size) for n in range(len(data) // size)]
    return [(c[0] / made_ground.UNITS, c[2] / made_ground.UNITS, c[8], c[9]) for c in corners]


PATCH = ['.......', '.......', '..ppp..', '..ppp..', '..ppp..', '.......', '.......']
STONE, SAND = 1.0 - made_land.CAVE_BAND[0], 1.0 - made_land.CAVE_BAND[1]      # the stored third v on the outline and inside


def near(a, b):
    return abs(a - b) < 1e-4


def test_a_pale_platform_in_a_cave_floor_has_a_rim_on_every_side_that_meets_floor():
    corners = apart_floor_model(PATCH)
    for axis, line in ((0, 2.0), (0, 5.0), (1, 2.0), (1, 5.0)):      # each outline side, away from the corners
        side = [c for c in corners if near(c[axis], line) and 2.5 <= c[1 - axis] <= 4.5]
        assert side and all(near(c[3], STONE) for c in side), (axis, line, side[:3])
    inner = [c for c in corners if near(c[0], 3.0) and near(c[1], 3.6)]
    assert inner and all(near(c[3], SAND) for c in inner), inner      # half a cell in, the sand whole
    assert all(near(c[2], (c[0] + c[1]) * made_land.CAVE_BAND[3]) for c in corners if c[3] < SAND - 1e-3)      # the picture runs on: no run of the line is straight


def test_a_patch_s_corner_is_round_not_a_right_angle():
    corners = apart_floor_model(PATCH)
    for x, z, sx, sz in ((2, 2, 1, 1), (5, 2, -1, 1), (2, 5, 1, -1), (5, 5, -1, -1)):
        at = lambda a, b: {round(c[3], 4) for c in corners if near(c[0], x + sx * a) and near(c[1], z + sz * b)}
        assert at(0.0, 0.0) == {round(STONE, 4)} and at(0.2, 0.2), (x, z)
        # on the diagonal, as far from both sides, the row lies nearer the stone than beside a straight side: the corner is cut round
        assert max(at(0.2, 0.2)) < max({round(c[3], 4) for c in corners if near(c[0], x + sx * 0.2) and near(c[1], z + sz * 1.4)}), (x, z)


def test_an_apart_ground_runs_whole_to_a_wall_a_drop_and_a_hole():
    rows = ['.......', '..###..', '..pppo.', '..pppo.', '..pppo.', '.......', '.......']
    heights = [[0] * 7 for _ in rows]
    for z in (2, 3, 4):
        heights[z][1] = -100      # a drop west of it
    corners = apart_floor_model(rows, heights=heights)
    assert not [c for c in corners if not (2 - 1e-4 <= c[0] <= 5 + 1e-4 and 2 - 1e-4 <= c[1] <= 5 + 1e-4)]      # nothing outside its cells
    for where in (lambda c: near(c[0], 2.0) and 2.5 < c[1] < 4.5, lambda c: near(c[1], 2.0) and 3.0 <= c[0] <= 4.0, lambda c: near(c[0], 5.0) and 3.0 <= c[1] <= 4.0):
        side = [c for c in corners if where(c)]
        assert side and all(near(c[3], SAND) for c in side), side[:3]      # toward the drop, the wall, the hole
    floor = [c for c in corners if near(c[1], 5.0) and 2.5 <= c[0] <= 4.5]
    assert floor and all(near(c[3], STONE) for c in floor), floor


def test_icefall_s_growth_has_a_ragged_strip_on_the_floor_beside_it():
    """BUG-5e1a7c4b: the growth's edge is a strip laid on the floor cell beside it, none toward a shut cell or past the growth itself."""
    import made_ice
    zone = dict(zone='icefall_cave_1f', kind='cave', width=4, height=1, cells=['...#'], walls=['   r'], floor=['cmm '], floor_kinds={'c': 'cave', 'm': 'growth'},
                heights=[[0, 0, 0, 0]])
    faces = made_ground.faces(zone, {'r': 1.0})
    wide = made_ice.FROST
    spans = sorted((min(p[0] for p in q), max(p[0] for p in q)) for q in faces['growth_edge'])
    assert spans == [(1 - wide, 1)], spans


# BUG-5e1a7bc1's pieces left after rules A to F (reports/tall-pieces-left-1228.md, 12-28 20:3x): one field a kind, from the real cells.
LEFT = {      # NW, NE, SW, SE
    'square_ruin_35_10': [(0.31, G), (0.31, G), (1.81, G), (1.81, R)],      # walked ground on the wall's line: base_point keeps it upright
    'square_ember_40_19': [(6.5, 'sand'), (7.5, R), (5.5, G), (7.5, R)],      # a square turn with a third level beside it
    'low_kindle_19_104': [(0.31, 'sand'), (0.1, B), (1.31, 'sand'), (1.31, R)],      # two low heights (sand and bed): no one foot
}


@pytest.mark.parametrize('name', sorted(LEFT))
def test_the_tall_pieces_left_have_no_piece_on_one_foot(monkeypatch, name):
    zone = block_field(monkeypatch, LEFT[name])
    assert not tall_on_one_foot(zone)


def test_at_a_tall_corner_a_flat_has_one_corner():
    """Rule G: no coursed piece on the foot (1.0, -0.4, 1.2) with two tops (reports/cave-corners-design-1228.md, section 9.3)."""
    foot, tops = (1.0, -0.4, 1.2), []
    for left, right in caps_of(a_lawn_beside_a_top_over_water()):
        if max(abs(a - b) for a, b in zip(left[0], foot)) < 1e-2 and max(abs(a - b) for a, b in zip(right[0], foot)) < 1e-2:
            tops.append((left[-1], right[-1]))
    assert not [t for t in tops if t[0] != t[1]], tops


def test_rock_behind_a_cell_that_stays_up_is_not_lowered():
    """Rule H: a column comes down for the camera whole or not at all. A walk at 1.31, two shut cells, land at 3.31 south: the cell by the
    walk stays up (its land lies over its cap), so the one behind it opens no view and both tops stand 4.31."""
    zone = dict(kind='route', cells=['.', '#', '#', '.'], walls=[' ', 'r', 'r', ' '], floor=['g', ' ', ' ', 'g'], floor_kinds={'g': 'grass'},
                heights=[[131], [131], [131], [331]], pitch=32)
    half = {(i, j): (4.31, 'rock') for i in (0, 1) for j in range(2, 6)}
    assert {h for h, _ in made_ground.walk_seen(zone, half).values()} == {4.31}


def test_one_flat_has_one_corner_where_a_walked_edge_meets_a_leaning_one():
    """A rock cell and a walked cell of one height over one lower ground: the walked side stands upright, the rock's leans. Two corners over
    their meeting point left a square cheek, a triangle across the wall (Ruin Valley (35,10), tall-corners design 2 section 9.9)."""
    zone = rock_zone(['#.', '..'], [[181, 181], [31, 31]])
    zone['walls'] = ['r ', '  ']
    faces = made_ground.faces(zone, made_ground.rock_field(zone)[0])
    across = [q for quads in faces.values() for q in quads if all(abs(x - 1.0) < 1e-6 for x, _, _ in q) and max(y for _, y, _ in q) - min(y for _, y, _ in q) > 1]
    assert not across, across


def test_the_face_of_a_dirt_top_that_looks_at_the_camera_wears_no_grass_fringe():
    """SAFARI ZONE EAST's low step at the water: the brown cell's south face wore a strip of green blades over its rock (BUG-5e1a7c25)."""
    zone = dict(kind='route', cells=['...', '...'], heights=[[81] * 3, [31] * 3], walls=['   '] * 2, floor=['ppp', 'ggg'],
                floor_kinds=dict(g='grass', p='path'))
    sides = made_ground.faces(zone, {}, lambda role: 'grass')['course_grass']
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    wear = {'course_grass': (None, dict(whole=dict(fringed(1.0), material=0), half=dict(fringed(0.5), material=0)), 1.0)}
    mesh = made_ground.model_of({'course_grass': sides}, wear, donor)['meshes'][0]
    face = list(struct.iter_unpack('<12f4B', mesh['data']))
    assert face and all(round(p[10], 3) == -0.05 for p in face), {round(p[10], 2) for p in face}


def sea_zone(cells, high=81, floor=None, **more):
    """A route of the cells `cells` ('~' the sea, '#' a shut raised ground at `high`, '.' a way at 81)."""
    heights = [[0 if c == '~' else 81 if c != '#' else high for c in r] for r in cells]
    return dict(kind='route', cells=cells, heights=heights, walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells],
                floor=floor or [''.join('p' if c == '.' else ' ' for c in r) for r in cells], floor_kinds={'p': 'path', 'g': 'grass', 's': 'sand'}, **more)


SEA_MASS = ['~~~~~~', '~~~~~~', '~~####', '~~####', '~~####', '~~####']


def bare(role):
    return 'bare' if role == 'rock' else 'sand' if role == 'sand' else 'grass'


def corner_sides(zone, x0, z0):
    """The coursed sides that stand in water within the corner cell (x0, z0) and half a cell round it."""
    sides = [s for role, ss in made_ground.faces(zone, TOPS, bare).items() if role.startswith('course_') for s in ss]
    return [s for s in sides if all(x0 - 0.3 <= p[0] <= x0 + 1.01 and z0 - 0.3 <= p[2] <= z0 + 1.01 for line in s for p in line)
            and min(p[1] for line in s for p in line) < 0]


def test_a_raised_ground_s_corner_at_water_is_one_slanting_face():
    """BUG-5e1a7c25 (rule K2): one corner point a quarter in stood two spurs and two cheeks; the corner is cut across by one point law."""
    near_ = corner_sides(sea_zone(SEA_MASS), 2, 2)
    assert near_
    assert not [s for s in near_ if s[0][0] == s[1][0]], 'a cheek on one foot'
    west = sorted({(round(line[-1][0], 4), round(line[-1][2], 4)) for s in near_ for line in s if line[0][0] < 1.95 and line[-1][2] >= 2.5 - 1e-6})
    assert len({x for x, _ in west}) == 1, ('the west crest is not one line', west)
    crest = {(round(line[-1][0], 4), round(line[-1][2], 4)) for s in near_ for line in s}
    foot = {(round(line[0][0], 4), round(line[0][2], 4)) for s in near_ for line in s}
    lean = west[0][0] - 2.0
    assert (round(2.0 + lean, 4), round(2.0 + lean, 4)) not in crest, ('the crest keeps its square corner', sorted(crest))
    assert (1.8, 1.8) not in foot and (2.05, 2.05) not in foot, ('the foot keeps its square corner or the moved point', sorted(foot))
    mid = lambda a, b: (round((a[0] + b[0]) / 2, 4), round((a[1] + b[1]) / 2, 4))
    assert mid((2.0 + lean, 2.5), (2.5, 2.0 + lean)) in crest and mid((1.8, 2.5), (2.5, 1.8)) in foot, (sorted(crest), sorted(foot))


def test_a_cut_corner_at_water_shares_every_edge_and_stands_no_tall_piece_on_one_foot():
    for cells in (SEA_MASS, ['~~~~~~', '~~~~~~', '~~##~~', '~~##~~', '~~~~~~', '~~~~~~'], ['~~~~~', '~~#~~', '~~~~~', '~~~~~'],
                  ['~~~~~~', '~####~', '~####~', '~~##~~', '~~##~~', '~~~~~~']):
        for high in (81, 131, 250):
            zone = sea_zone(cells, high=high)
            for row in (None, bare):
                left = holes(zone, (0.3, 0.3, len(cells[0]) - 0.3, len(cells) - 0.3), row)
                assert not left, (cells, high, left[:3])
            assert not tall_on_one_foot(zone), (cells, high)


def test_a_walked_corner_at_water_keeps_its_corner():
    walked = sea_zone(['~~~~', '~~..', '~~..'])
    tops = made_ground.faces(walked, TOPS, bare).get('path', [])
    assert any(abs(p[0] - 2.0) < 1e-6 and abs(p[2] - 1.0) < 1e-6 for q in tops for p in q), 'a walked cell keeps its corner'


def test_a_cut_corner_over_water_by_a_way_wears_the_rim_s_rock():
    """BUG-5e1a7c25 (rules K1, B1): the cut cell's land quarter is the rim's rock, not the way's tan."""
    cells = ['~~~~~', '~#...', '~#...', '~#...']
    zone = made_ground.laid(made_water.under_rocks(sea_zone(cells, slants=[[1, 1, 1]])))
    half = made_ground.surface(zone, TOPS)
    assert half[3, 3][1] == 'rock', ('the cut cell\'s land quarter wears', half[3, 3])
    assert all(half[q][1] == 'bed' for q in ((2, 2), (3, 2), (2, 3)))
    assert not holes(zone, (0.3, 0.3, 4.7, 3.7), bare)
    plain = made_ground.surface(made_ground.laid(made_water.under_rocks(sea_zone(cells))), TOPS)
    assert all(half[q] == plain[q] for q in half if cells[q[1] // 2][q[0] // 2] == '.'), 'no walked half cell changes'


RIM_WAY = ['~~~~~', '~#...', '~#...', '~###.', '~~~#.', '~~~#.']


def test_the_rim_of_a_raised_way_runs_unbroken_round_its_corners():
    """Safari Zone East's corner: the corner cells are rock like the lips beside them (rule B1)."""
    zone = sea_zone(RIM_WAY)
    _, faces = made_ground.rock_field(zone)
    assert {faces[c][1] for c in faces} == {'rock'}, faces
    half = made_ground.surface(zone, TOPS)
    assert all(half[q] == (0.81, 'path') for q in half if RIM_WAY[q[1] // 2][q[0] // 2] == '.'), 'the walked cells stay the way'
    worn = {role for role, ss in made_ground.faces(zone, TOPS, bare).items() if role.startswith('course_') for left, right in ss
            if all(p[0] < 2.0 + 1e-6 and p[2] > 2.0 - 1e-6 or p[2] > 4.0 - 1e-6 and p[0] < 4.0 + 1e-6 for p in list(left) + list(right))}
    assert worn == {'course_bare'}, ('the rim\'s faces round its corner wear', sorted(worn))


def test_a_cell_with_no_rock_lip_beside_it_keeps_its_ground():
    zone = dict(zone='x', kind='route', width=5, height=4, cells=['.....', '###..', '###..', '###..'], walls=['     ', 'rrr  ', 'rrr  ', 'rrr  '],
                floor=['sssss', '   ss', '   ss', '   ss'], floor_kinds={'s': 'sand'}, heights=[[81] * 5] + [[31] * 5 for _ in range(3)])
    assert made_ground.rock_field(zone)[1][2, 1] == (0.81, 'sand'), 'a sand-faced cell with no lip beside it keeps its sand'
    lawn = sea_zone(['~~~~~', '~#...', '~#...', '~###.', '~~~#.'], floor=['     ', '  ggg', '  ggg', '    g', '    g'])
    faces = made_ground.rock_field(lawn)[1]
    assert {g for _, g in faces.values()} <= {'grass', 'rock'} and faces[1, 3][1] == 'grass', 'a lawn\'s bank keeps its lawn'


def lip_points(zone, crest_z):
    """The points of the banded mesh that lie past the crest and level with it: the turned-out lip alone."""
    def ridged(high):      # a top band thin enough to be turned out (LIP_BAND)
        ups = (0.0, 0.2, 0.4, 0.6, 0.85, 1.0)
        rows = [dict(up=u, back=0.0, up_value=u * high, fringe=(0.5, 0.9) if u in (0.0, 0.2, 0.85, 1.0) else None,
                     colour=(9, 9, 9, 255) if u in (0.0, 0.2, 0.85, 1.0) else (1, 1, 1, 255)) for u in ups]
        return dict(high=high, rate=0.5, rows=rows, material=0)
    courses = {r: s for r, s in made_ground.faces(zone, TOPS, lambda role: 'grass').items() if r.startswith('course_')}
    donor = dict(textures=[], materials=[dict(name='cliff03')])
    wear = {r: (None, dict(whole=dict(ridged(1.0), material=0), half=dict(ridged(0.5), material=0)), 1.0) for r in courses}
    mesh = made_ground.model_of(courses, wear, donor)['meshes'][0]
    return [p for p in struct.iter_unpack('<12f4B', mesh['data']) if p[2] / 100 < crest_z - 0.04 and p[1] / 100 > 0.74]


def test_no_lip_lies_out_over_water_from_a_bare_ground():
    """BUG-5e1a7c25 (rule L): three short dark lips stood out over the water at the raised ground's edge."""
    out = lip_points(sea_zone(['~~~', '~~~', '...', '...']), 2.0)
    assert not out, ('a lip lies out over the water', [(round(p[0] / 100, 2), round(p[1] / 100, 2), round(p[2] / 100, 2)) for p in out[:4]])


def test_the_lip_over_land_and_a_lawn_s_lip_over_water_stay():
    land = dict(kind='route', cells=['...', '...'], heights=[[31] * 3, [81] * 3], walls=['   '] * 2, floor=['ggg', 'ppp'], floor_kinds=dict(g='grass', p='path'))
    out = lip_points(land, 1.0)
    assert out and all(round(p[10], 3) == -0.05 for p in out), 'over land the bare lip stays, with no fringe'
    assert lip_points(sea_zone(['~~~', '~~~', '...', '...'], floor=['   ', '   ', 'ggg', 'ggg']), 2.0), 'a lawn keeps its lip over water'


def test_a_cave_side_lower_than_a_course_stands_on_the_floor_s_edge():
    """BUG-5e1a7c44: the lowest course is cut by the ground. The donor's row at the cut lies back from its foot's line, and drawn back by
    that the rock's foot stood behind the floor's edge, with nothing between the two (ICEFALL CAVE, black slots)."""
    rows = [dict(up=u, back=b, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u, b in ((0.0, 0.0), (0.31, 0.37), (1.0, 0.5))]
    wear = {'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=1.0, donor='d')}, 1.0)}
    for rise in (0.69, 1.69):      # alone, and under a whole course
        side = ([(9.0, 0.31, 23.0), (8.5, 0.31 + rise, 23.0)], [(9.0, 0.31, 22.0), (8.5, 0.31 + rise, 22.0)])
        beside = ([(9.0, 0.31, 24.0), (8.5, 0.31 + rise, 24.0)], side[0])      # a wall's sides share their lines
        mesh = made_ground.course_mesh({'course_cave': [side, beside]}, wear)
        corners = [struct.unpack_from('<12f', mesh['data'], at) for at in range(0, len(mesh['data']), 52)]
        points = {tuple(round(c / made_ground.UNITS, 3) for c in p[:3]) for p in corners}
        for x, y in ((9.0, 0.31), (8.5, round(0.31 + rise, 3))):
            assert {(x, y, 22.0), (x, y, 23.0)} <= points, (rise, sorted(points))


@pytest.mark.parametrize('cells, level', [
    (('.....', '..#..', '..#..', '..#..', '.....'), [(2.35, 1.55), (2.65, 2.5), (2.35, 2.5), (2.65, 3.45)]),      # one cell wide, along z
    (('.....', '.....', '.###.', '.....', '.....'), [(1.55, 2.35), (2.5, 2.65), (2.5, 2.35), (3.45, 2.65)]),      # and along x
    (('.....', '.....', '..#..', '.....', '.....'), [(2.35, 2.35), (2.65, 2.65), (2.35, 2.65), (2.65, 2.35)]),      # a block alone
    (('.....', '.##..', '..#..', '..#..', '.....'), [(1.55, 1.35), (1.55, 1.65), (2.35, 2.5), (2.65, 3.45)])])     # a bend
def test_a_cave_wall_one_cell_wide_has_a_flat_top(cells, level):
    """BUG-5e1a7c44: the two slopes of a wall one cell wide met in a sharp ridge (beside Navel Rock's stair, two points higher than
    the rock next to them). FireRed's wall there has a flat top: 0.4 of the cell stands level along it, and nothing opens in the rock."""
    faces = made_ground.faces(_cave(*cells), TOPS, lambda role: 'cave')
    tris = triangles(faces)
    top = max(p[1] for t in tris for p in t)
    flat = [t for t in tris if all(abs(p[1] - top) < 1e-6 for p in t)]
    for x, z in level:
        assert any(_covers(t, x, z) for t in flat), (x, z)
    assert not unshared(tris, (0.76, 0.76, 4.24, 4.24))


def _covers(tri, x, z):
    """The point lies in the triangle or on its edge, seen from straight above."""
    turns = [(tri[(n + 1) % 3][0] - tri[n][0]) * (z - tri[n][2]) - (tri[(n + 1) % 3][2] - tri[n][2]) * (x - tri[n][0]) for n in range(3)]
    return all(t >= -1e-9 for t in turns) or all(t <= 1e-9 for t in turns)


# Rock cells left off their row (BUG-5e1a7bc1, design/rock-slope-rows-design-1230.md): rows cut from the standing zone files as they stand.
def rows_field(zone, under=()):
    """(tops, faces) of `zone` laid, its surface and faces run to their end."""
    laid = made_ground.laid(zone, under=under)
    field = made_ground.rock_field(laid)
    made_ground.surface(laid, {'r': 1.0})
    made_ground.faces(laid, {'r': 1.0}, lambda role: 'cliff')
    return field


def stands(field, cell):
    tops, faces = field
    return tops.get(cell, faces.get(cell, (None,))[0])


FOUR_ROWS = {      # four_island, x 34..46, z 7..18
    'kind': 'town',
    'cells': [
        '#############',
        '#############',
        '#############',
        '#############',
        '#############',
        '####.########',
        '~~.....######',
        '~~.....######',
        '~~~~~~~######',
        '~~~~~~~######',
        '~~~~~~~######',
        '~~~~~~~######',
    ],
    'walls': [
        'rrrrrrrrrrrrr',
        'rrrrrrrrrrrrr',
        'rrrrrrrrrrrrr',
        'rrrrrrrrrrrrr',
        'rrrrrrrrrrrrr',
        'rrrr rrrrrrrr',
        '       rrrrrr',
        '       rrrrrr',
        '       rrrrrr',
        '       rrrrrr',
        '       rrrrrr',
        '       rrrrrr',
    ],
    'tops': [
        'TTTTTTTTTTTTT',
        '            T',
        'TTTTTTTTTTT T',
        '          T T',
        '          T T',
        '          T T',
        '          T T',
        '          T T',
        '          T T',
        '          T T',
        '          T T',
        '          T T',
    ],
    'floor': [
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '    g        ',
        'ggggggg      ',
        'ggggggg      ',
        'ggggggg      ',
        'ggggggg      ',
        'ggggggg      ',
        'ggggggg      ',
    ],
    'south_walls': [
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
        '             ',
    ],
    'heights': [
        [31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [0, 0, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [0, 0, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [0, 0, 0, 0, 0, 0, 0, 31, 31, 31, 31, 31, 31],
        [0, 0, 0, 0, 0, 0, 0, 31, 31, 31, 31, 31, 31],
        [0, 0, 0, 0, 0, 0, 0, 31, 31, 31, 31, 31, 31],
        [0, 0, 0, 0, 0, 0, 0, 31, 31, 31, 31, 31, 31],
    ],
    'floor_kinds': {'g': 'grass'},
    'gate_floors': [[3, 4, 31, 'g'], [3, 5, 31, 'g'], [4, 4, 31, 'g'], [4, 5, 31, 'g'], [5, 4, 31, 'g'], [5, 5, 31, 'g']],
    'mouths': [[4, 5]],
    'mouth_bodies': [[2.3403, 6.6597, 1.8398, 4.2487, 1, 4, 5]],
    'gate_legs': [[2, 4, 31], [2, 5, 31], [6, 4, 31], [6, 5, 31]],
    'mouth_boxes': [[3.6148000000000025, 5.3851999999999975, 0.31, 2.1008, 2.0, 4.2486999999999995]],
    'mouth_darks': [3.1999999999999993],
    'mounds': [None],
    'spots': [{'cell': [2, 6]}],
    'doors': [{'cells': [[4, 5]]}],
}


NAVEL_ROWS = {      # navel_rock_exterior, x 0..18, z 0..12
    'kind': 'route',
    'cells': [
        '~~~~~~~~~~~~~~~~~~~',
        '~~~~###########~~~~',
        '~~~#############~~~',
        '~~####.#####.####~~',
        '~~###############~~',
        '~~###.#######.###~~',
        '~~###.#######.###~~',
        '~~###########.###~~',
        '~~####.##.#######~~',
        '~~#####.....#####~~',
        '~~#####.....#####~~',
        '~~~#####...#####~~~',
        '~~~~~~~~...~~~~~~~~',
    ],
    'walls': [
        '                   ',
        '    rrrrrrrrrrr    ',
        '   rrrrrrrrrrrrr   ',
        '  rrrr rrrrr rrrr  ',
        '  rrrwrrrrrrrwrrr  ',
        '  rrr rrrrrrr rrr  ',
        '  rrr rrrrrrr rrr  ',
        '  rrrwrrrrrrr rrr  ',
        '  rrrr rr rrwrrrr  ',
        '  rrrrr     rrrrr  ',
        '  rrrrr     rrrrr  ',
        '   rrrrr   rrrrr   ',
        '                   ',
    ],
    'tops': [
        '                   ',
        '                   ',
        '    T         T    ',
        '        TTT        ',
        '        TTT        ',
        '        TTT        ',
        '         T         ',
        '                   ',
        '    T         T    ',
        '     T       T     ',
        '                   ',
        '                   ',
        '                   ',
    ],
    'floor': [
        'ggggggggggggggggggg',
        'gggg           gggg',
        'ggg             ggg',
        'gg    p     p    gg',
        'gg               gg',
        'gg   p       p   gg',
        'gg   p       p   gg',
        'gg           p   gg',
        'gg    p  g       gg',
        'gg     ppppp     gg',
        'gg     ppppp     gg',
        'ggg     xxx     ggg',
        'ggggggggkkkgggggggg',
    ],
    'heights': [
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0, 0, 0],
        [0, 0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 81, 0, 0],
        [0, 0, 0, 81, 81, 81, 81, 81, 56, 56, 56, 81, 81, 81, 81, 81, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 31, 31, 31, 0, 0, 0, 0, 0, 0, 0, 0],
    ],
    'floor_kinds': {'g': 'grass', 'p': 'path', 'x': 'stairs', 'k': 'plank'},
    'boulders': [[5, 4, 1, 1], [13, 4, 1, 1], [5, 7, 1, 1], [12, 8, 1, 1]],
    'gate_floors': [[8, 7, 81, 'g'], [8, 8, 81, 'g'], [9, 7, 81, 'g'], [9, 8, 81, 'g'], [10, 7, 81, 'g'], [10, 8, 81, 'g']],
    'gate_legs': [[7, 7, 81], [7, 8, 81], [11, 7, 81], [11, 8, 81]],
    'mouths': [[9, 8]],
    'mouth_bodies': [[7.3403, 11.6597, 4.8398, 7.2487, 1, 9, 8]],
    'mouth_boxes': [[8.6148, 10.3852, 0.81, 2.6008, 5.0, 7.2487]],
    'mouth_darks': [6.2],
    'mounds': [None],
    'doors': [{'cells': [[9, 8]]}],
    'band_faces': ['                   ', '                   ', '                   ', '   W           E   ', '  WWE  W   E  WEE  ', '  WWE WW   EE WEE  ', '  WWE W     E WEE  ', '  WWE         WEE  ', '  WW           EE  ', '  W             E  ', '                   ', '                   ', '                   '],
    'south_faces': ['                   ', '                   ', '     UUUUUUUUU     ', '    UU       UU    ', '                   ', '                   ', '       UU UU       ', '      UUUUUUU      ', '       UU UU       ', '   UU         UU   ', '  UUUUU     UUUUU  ', '   UUUUU   UUUUU   ', '                   '],
    'cuts': [[7, 3, 1], [11, 3, -1], [6, 4, 1], [12, 4, -1], [5, 8, -1], [13, 8, 1], [6, 9, -1], [12, 9, 1]],
}


def test_a_cell_left_in_a_hole_by_the_walk_steps_is_filled_last():
    assert stands(rows_field(FOUR_ROWS), (7, 8)) == 1.31


def test_no_lane_of_rock_one_cell_wide_lies_under_the_rock_on_both_its_sides():
    field = rows_field(NAVEL_ROWS)
    lane = [(2, 5), (3, 5), (4, 5), (14, 5), (15, 5), (16, 5), (6, 7)]
    assert [stands(field, c) for c in lane] == [1.81] * 7
    for x, z in ((5, 5), (5, 6), (13, 5), (13, 6), (13, 7)):
        assert NAVEL_ROWS['cells'][z][x] == '.' and NAVEL_ROWS['heights'][z][x] == 81 and (x, z) not in field[1]


def test_filling_moves_no_held_cell():
    field = rows_field(NAVEL_ROWS)
    assert [stands(field, (9, v)) for v in (6, 7)] == [0.81, 0.81]
    laid = made_ground.laid(NAVEL_ROWS)
    for x, z in ((5, 4), (13, 4), (5, 7), (12, 8)):
        assert laid['floor'][z][x] == NAVEL_ROWS['floor'][z][x]


def test_after_the_rock_field_no_free_rock_cell_has_three_higher_sides():
    chance = random.Random(1230)
    for n in range(60):
        blocks = [[(chance.choice('r.~'), chance.choice((31, 81, 131))) for _ in range(4)] for _ in range(4)]
        marked = [[chance.random() < 1 / 3 for _ in range(4)] for _ in range(4)]
        rows = {'cells': [], 'walls': [], 'tops': [], 'floor': [], 'heights': []}
        for z in range(8):
            row = [blocks[z // 2][x // 2] for x in range(8)]
            rows['cells'].append(''.join('#' if k == 'r' else k for k, _ in row))
            rows['walls'].append(''.join('r' if k == 'r' else ' ' for k, _ in row))
            rows['tops'].append(''.join('T' if k == 'r' and marked[z // 2][x // 2] else ' ' for x, (k, _) in enumerate(row)))
            rows['floor'].append('g' * 8)
            rows['heights'].append([0 if k == '~' else h for k, h in row])
        tops, faces = rows_field(dict(rows, kind='route', floor_kinds={'g': 'grass'}))
        for x in range(1, 7):
            for z in range(1, 7):
                if (x, z) not in tops and (x, z) not in faces:
                    continue
                high = stands((tops, faces), (x, z))
                up = [stands((tops, faces), c) for c in ((x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1))]
                over = [u is not None and u >= high + 0.5 for u in up]
                assert not (sum(over) >= 3 or over[0] and over[1] or over[2] and over[3]), (n, x, z, high, up)


TANOBY_ROWS = {      # tanoby_ruins, x 112..126, z 5..15
    'kind': 'route',
    'cells': [
        '~~~..#######..#',
        '~~..#########..',
        '~~.###########.',
        '~~.###########.',
        '~~.###########.',
        '~~.###.#.#.###.',
        '~~.####...####.',
        '~~..###...###..',
        '~~~..##...##..~',
        '~~~~..........~',
        '~~~~~......~~~~',
    ],
    'walls': [
        '     rrrrrrr  w',
        '    rrrrrrrrr  ',
        '   rrgrrrrrgrr ',
        '   rrgrrrrrgrr ',
        '   rrgrrrrrgrr ',
        '   rrr r r rrr ',
        '   rrrr   rrrr ',
        '    rrr   rrr  ',
        '     rr   rr   ',
        '               ',
        '               ',
    ],
    'tops': [
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
    ],
    'floor': [
        'gggss       ss ',
        'ggss         ss',
        'ggs           s',
        'ggs           s',
        'ggs           s',
        'ggs   s s s   s',
        'ggs    sss    s',
        'ggss   xxx   ss',
        'gggss  xxx  ssg',
        'ggggssssssssssg',
        'gggggssssssgggg',
    ],
    'south_walls': [
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
        '               ',
    ],
    'heights': [
        [0, 0, 0, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 0],
        [0, 0, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31],
        [0, 0, 31, 31, 31, 31, 31, 31, 131, 31, 31, 31, 31, 31, 31],
        [0, 0, 31, 31, 31, 131, 131, 131, 131, 131, 131, 131, 31, 31, 31],
        [0, 0, 31, 31, 31, 131, 131, 131, 131, 131, 131, 131, 31, 31, 31],
        [0, 0, 31, 31, 31, 131, 131, 131, 131, 131, 131, 131, 31, 31, 31],
        [0, 0, 31, 31, 31, 131, 131, 131, 131, 131, 131, 131, 31, 31, 31],
        [0, 0, 31, 31, 31, 106, 106, 106, 106, 106, 106, 106, 31, 31, 31],
        [0, 0, 0, 31, 31, 31, 56, 56, 56, 56, 56, 31, 31, 31, 0],
        [0, 0, 0, 0, 31, 31, 31, 31, 31, 31, 31, 31, 31, 31, 0],
        [0, 0, 0, 0, 0, 31, 31, 31, 31, 31, 31, 0, 0, 0, 0],
    ],
    'floor_kinds': {'g': 'grass', 's': 'sand', 'x': 'stairs'},
    'spots': [{'cell': [9, 6]}, {'cell': [13, 0]}],
    'doors': [{'cells': [[8, 5]]}],
}


def test_a_flight_s_cheek_stands_at_its_head_from_head_to_foot():
    field = rows_field(TANOBY_ROWS, under=[(7, 5), (9, 5)])
    assert [stands(field, c) for c in ((6, 7), (6, 8), (10, 7), (10, 8))] == [1.31] * 4


def inland_cut(cuts):
    """A lawn north and west of a mass of rock whose north-west edge is one diagonal, its tops inside."""
    cells = ['.......', '...####', '..#####', '.######', '.######']
    heights = [[81] * 7 for row in cells]
    tops = ['       ', '       ', '    TTT', '   TTTT', '  TTTTT']
    return dict(rock_zone(cells, heights, tops), width=7, height=5, cuts=cuts)


@pytest.mark.parametrize('row', (None, lambda role: 'cliff'))
def test_a_slanting_inland_wall_stands_on_its_cells_diagonal(row):
    zone = inland_cut([[3, 1, 1], [2, 2, 1], [1, 3, 1]])
    faces = made_ground.faces(zone, {}, row)
    steep = [t for t in triangles(faces) if max(p[1] for p in t) - min(p[1] for p in t) > 1e-6]
    feet = {(p[0], p[2]) for t in steep for p in t if abs(p[1] - 0.81) < 1e-6 and 1.05 < p[2] < 3.95 and 1.05 < p[0] < 3.95}
    assert feet and all(abs(x + z - 5) < 1e-6 for x, z in feet), sorted(feet)
    assert not unshared(triangles(faces), (0.5, 0.5, 6.5, 4.5))


def test_a_cut_cell_between_rock_takes_the_ground_of_its_line():
    """The wall's end has rock on both outer sides: it takes the ground of the next cell of its line; one level with its walk stays square."""
    zone = dict(kind='route', cells=['######', '..####', '..####', '.#####'], cuts=[[2, 2, 1], [3, 1, 1], [1, 3, 1]])
    lawn, rock = (1.81, 'grass'), (2.81, 'rock')
    half = {(i, j): lawn if zone['cells'][j // 2][i // 2] == '.' else rock for i in range(12) for j in range(8)}
    half.update({(i, j): lawn for i in (2, 3) for j in (6, 7)})      # (1, 3) stands level with the lawn beside it
    got = made_ground.slanted(zone, dict(half))
    for x, z in ((3, 1), (2, 2)):
        assert [got[q] for q in ((2 * x, 2 * z), (2 * x + 1, 2 * z), (2 * x, 2 * z + 1))] == [lawn] * 3, (x, z)
        assert got[2 * x + 1, 2 * z + 1] == rock
    assert all(got[i, j] == half[i, j] for i in (2, 3) for j in (6, 7))
    assert set(made_ground.slant_points(zone, got)) == {(8, 3), (7, 4), (6, 5), (5, 6)}


def test_a_slanting_wall_leaves_every_walked_half_cell():
    zone = inland_cut([[3, 1, 1], [2, 2, 1], [1, 3, 1]])
    with_, without = made_ground.surface(zone, {}), made_ground.surface(inland_cut([]), {})
    assert with_ != without
    walked = [(i, j) for j in range(10) for i in range(14) if zone['cells'][j // 2][i // 2] == '.']
    assert walked and [with_[q] for q in walked] == [without[q] for q in walked]


@pytest.mark.parametrize('height', (1.0, 2.5, 4.0))
def test_a_slanting_wall_shares_every_edge_and_stands_no_tall_piece_on_one_foot(height):
    cells = ['.......', '.#####.', '.#####.', '.#####.', '.#####.', '.#####.', '.......']
    heights = [[81] * 7 for row in cells]
    tops = ['       ', '       ', '  TTT  ', '  TTT  ', '  TTT  ', '       ', '       ']
    zone = dict(rock_zone(cells, heights, tops), width=7, height=7, cuts=[[1, 2, 1], [2, 1, 1], [4, 1, -1], [5, 2, -1]])
    assert made_ground.laid_cuts(zone, made_ground.surface(zone, {}))
    assert not unshared(triangles(made_ground.faces(zone, {}, lambda role: 'grass')), (0.5, 0.5, 6.5, 6.5))
    for left, right in [c for role, items in made_ground.faces(zone, {}, lambda role: 'grass').items() if role.startswith(made_ground.COURSED) for c in items]:
        a, b, c = left[0], left[-1], right[-1]
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        area = sum((u[i - 2] * v[i - 1] - u[i - 1] * v[i - 2]) ** 2 for i in range(3))
        assert not (max(b[1], c[1]) - a[1] >= 1.5 - 1e-3 and (area > 1e-8 or len(left) > 2 or len(right) > 2)), (left, right)


def south_wall_field(north_top):
    cells = ['.....', '#####', '#####', '#####', '#####', '#####', '.....']
    heights = [[150] * 5, [0] * 5, [150] * 5, [0] * 5, [300] * 5, [0] * 5, [300] * 5]
    tops = ['     ', '     ', 'TTTTT' if north_top else '     ', '     ', 'TTTTT', '     ', '     ']
    return dict(rock_zone(cells, heights, tops), width=5, height=7, south_faces=['     '] * 3 + [' UUU '] + ['     '] * 3)


def test_a_south_wall_between_two_tops_stands_with_the_rock_north_of_it():
    _, faces = made_ground.rock_field(south_wall_field(True))
    _, plain = made_ground.rock_field(dict(south_wall_field(True), south_faces=None))
    assert [faces[x, 3][0] for x in (1, 2, 3)] == [2.5] * 3, faces
    assert {c: f for c, f in faces.items() if c[1] != 3} == {c: f for c, f in plain.items() if c[1] != 3}


def test_a_south_wall_with_one_top_beside_it_stands_as_it_did():
    _, faces = made_ground.rock_field(south_wall_field(False))
    assert [faces[x, 3][0] for x in (1, 2, 3)] == [4.0] * 3, faces


def test_a_small_mound_of_snow_has_no_raised_spine():
    """BUG-5e1a7c4b: south of 1F's pillars the white mound had a course one cell wide standing out of it, bare rock in the white."""
    cells = ['.......', '.###...', '.###...', '.###...', '.###...', '.###...', '.......']
    tops = lambda zone: {made_ground.surface(zone, {'r': 1.0})[i, j][0] for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' for i in (2 * x, 2 * x + 1) for j in (2 * z, 2 * z + 1)}
    assert tops(dict(_cave(*cells), zone='icefall_cave_1f')) == {1.0}
    assert tops(dict(_cave(*cells), zone='other_cave')) == {1.0, 2.0}, 'a cave that wears no snow keeps its courses'
    wide = ['########'] * 8
    deep = made_ground.surface(dict(_cave(*(['.' * 8] + wide + ['.' * 8])), zone='icefall_cave_1f'), {'r': 1.0})
    assert deep[8, 10][0] > 1.0, 'a wide mass still rises in courses'

def _made(zone):
    """faces() of a made cave with the rock row, taken on through model_of to its end."""
    faces = made_ground.faces(zone, TOPS, lambda role: 'cave')
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u in (0.0, 1.0)]
    wear = {role: (0, None, 0.25) for role in faces}
    wear['course_cave'] = (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=0.5, donor='d')}, 1.0)
    model = made_ground.model_of(faces, wear, dict(textures=[], materials=[{}]))
    return faces, model


_SPUR_ICE = dict(heights=[[100] * 9] * 2 + [[0] * 9] * 3)


@pytest.mark.parametrize('cells, more, top, stretches, sides', [
    (['.......', '...#...', '...#...', '.#####.', '.#####.', '.#####.', '.......'], {}, 1.0, [(3.5, 1.7, 3.5, 'z')], 2),      # on its own height
    (['#########'] * 3 + ['##.###.##', '.........'], _SPUR_ICE, 2.0, [(4.5, 1.5, 2.5, 'z')], 2),      # Icefall's: under a higher course
    (['........', '....###.', '....###.', '.######.', '........'], {}, 1.0, [(3.5, 1.7, 4.5, 'x')], 1),      # into a mass's corner
    (['.......', '...#...', '...#...', '.###...', '...#...', '...#...', '.......'], {}, 1.0, [(3.5, 1.7, 5.3, 'z'), (3.5, 1.7, 3.2, 'x')], 2),
    (['.......', '...#...', '...#...', '.#####.', '...#...', '...#...', '.......'], {}, 1.0, [(3.5, 1.7, 5.3, 'z'), (3.5, 1.7, 5.3, 'x')], 2),
])
def test_a_one_cell_cave_wall_s_top_runs_level_to_the_rock_it_joins(cells, more, top, stretches, sides):
    """BUG-5e1a7c44: at its root the level top closed to one point, a white gable on the foot of the wall behind (Icefall's entrance)."""
    zone = _cave(*cells, **more)
    faces, _ = _made(zone)
    tris = triangles(faces)
    flat = [t for t in tris if all(abs(p[1] - top) < 1e-6 for p in t)]
    lost = []
    for across, start, end, along in stretches:
        for n in range(int(round((end - start) / 0.05)) + 1):
            s = start + 0.05 * n
            at = lambda off: (across + off, s) if along == 'z' else (s, across + off)
            wide = [any(_covers(t, *at(off)) for t in flat) for off in (-0.15, 0.15)]
            if not any(_covers(t, *at(0)) for t in flat) or sum(wide) < sides:
                lost.append(at(0))
    assert not lost, (len(lost), lost[:6])
    width, height = len(cells[0]), len(cells)
    assert not unshared(tris, (0.26, 0.26, width - 0.26, height - 0.26))


_LADDER = dict(floor=['ccccc', 'cclcc', 'ccccc'], floor_kinds={'c': 'cave', 'l': 'ladder'})


@pytest.mark.parametrize('cells, more', [(['.....'] * 3, _LADDER), (['.....', '.....', '#####', '#####', '#####', '.....'], dict(stood=[(2, 1)], pitch=46)),
    (['.....', '.....', '#####', '#####', '#####', '.....'], dict(stood=[(2, 1)], pitch=46, heights=[[0] * 5] * 2 + [[100] * 5] * 3 + [[0] * 5]))])
def test_the_top_step_lays_nothing_where_no_ridge_parts_a_cell_s_halves(cells, more):
    """BUG-5e1a7c44: a ladder pit's wall and rock lowered for somebody stood got an upright face in the top's picture, over the side's own."""
    faces, _ = _made(_cave(*cells, **more))
    assert not [f for f in faces.get('lid', ()) if max(p[1] for p in f) - min(p[1] for p in f) > 1e-6]
    seen = [tuple(sorted(tuple(round(c, 3) for c in p) for p in t)) for t in triangles(faces)]
    seen = [t for t in seen if len(set(t)) == 3]
    assert len(seen) == len(set(seen)), len(seen) - len(set(seen))


@pytest.mark.parametrize('cells, more, high', [
    (['....'] * 4, dict(heights=[[50] * 4] * 2 + [[0] * 4] * 2), 0.5),
    (['....'] * 4, dict(heights=[[4] * 4] * 2 + [[0] * 4] * 2), 0.04),
    (['.....', '.....', '#####', '#####', '#####', '.....'], dict(stood=[(2, 1)], pitch=46), None),
    (['.....', '.....', '#####', '#####', '#####', '.....'], dict(stood=[(2, 1)], pitch=46, heights=[[0] * 5] * 2 + [[100] * 5] * 3 + [[0] * 5]), None),
])
def test_every_upright_side_of_a_coursed_cave_is_a_side_of_its_course(cells, more, high):
    """BUG-5e1a7c44: FireRed's ledge on Ruby Path was a band of broad smeared stripes: a cave's upright faces never reached its course."""
    faces, model = _made(_cave(*cells, **more))
    width, height = len(cells[0]), len(cells)
    inside = [f for f in faces.get('wall', ()) if all(0.01 < p[0] < width - 0.01 and 0.01 < p[2] < height - 0.01 for p in f)]
    assert not inside, inside[:2]
    assert faces.get('course_cave')
    if high is None:
        return
    course = made_ground.model_of({'course_cave': faces['course_cave']}, {'course_cave': (None, {'whole': dict(high=1.0, rows=[
        dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u in (0.0, 1.0)], material=0, rate=0.5, donor='d')}, 1.0)},
        dict(textures=[], materials=[{}]))
    mesh = course['meshes'][-1]
    corners = [struct.unpack_from('<12f', mesh['data'], at) for at in range(0, len(mesh['data']), 52)]
    step = [(round(c[1] / made_ground.UNITS, 3), round(c[9], 3)) for c in corners if abs(c[2] / made_ground.UNITS - 2) < 1e-3]
    assert {v for y, v in step if y < 1e-3} == {round(1 - high, 3)} and {v for y, v in step if abs(y - high) < 1e-3} == {1.0}, sorted(set(step))

@pytest.mark.parametrize('role, cells, more', [
    ('pit', ['.....'] * 3, _LADDER),
    ('shore', ['.....', '.~~~.', '.~~~.', '.....'], {}),
])
def test_a_pit_s_and_a_pool_s_sides_wear_the_walls_stone_at_the_walls_measure(role, cells, more):
    """BUG-5e1a7c44: they stood on the plain rule at the ground's measure, the wall's stone twice as wide, taller and upside down."""
    faces, _ = _made(_cave(*cells, **more))
    sides = [f for f in faces[role] if max(p[1] for p in f) - min(p[1] for p in f) > 1e-6]
    assert sides
    rows = [dict(up=u, back=u * 0.5, up_value=u, fringe=None, colour=(255, 255, 255, 255)) for u in (0.0, 1.0)]
    wear = {role: (0, None, 0.25), 'course_cave': (None, {'whole': dict(high=1.0, rows=rows, material=0, rate=0.5, donor='d')}, 1.0)}
    mesh = made_ground.model_of({role: sides}, wear, dict(textures=[], materials=[{}]))['meshes'][-1]
    corners = [struct.unpack_from('<8f', mesh['data'], at) for at in range(0, len(mesh['data']), 32)]
    for k, side in enumerate(sides):
        high = max(p[1] for p in side)
        for p, c in zip(side, corners[4 * k:4 * k + 4]):
            along = p[0] if len({q[2] for q in side}) == 1 else p[2]
            assert (round(c[6], 4), round(c[7], 4)) == (round(along * 0.5, 4), round(1.0 - (high - p[1]), 4)), (p, c[6], c[7])


# BUG-5e1a7c69 (rule H, design/raised-ground-rim-corner-design-1231.md): between two rock tops a flank one cell long is no face of its own
JOG = ['.......', '.......', '...###.', '..####.', '..####.', '..####.', '.......']


def two_tops(monkeypatch, rows, high=2.5, low=1.0, lawn=False):
    """A field of rock tops, `high` where `rows` has '#' and `low` elsewhere (a lawn at `low` with `lawn`); its surface patched."""
    half = {}
    for z, row in enumerate(rows):
        for x, c in enumerate(row):
            h, role = (high, 'rock') if c == '#' else (low, 'grass' if lawn else 'rock')
            for i in (2 * x, 2 * x + 1):
                half[i, 2 * z] = half[i, 2 * z + 1] = (h, role)
    up = lambda c: c == '#' or not lawn
    zone = dict(kind='route', cells=[''.join('#' if up(c) else '.' for c in r) for r in rows], walls=[''.join('r' if up(c) else ' ' for c in r) for r in rows],
                floor=[''.join(' ' if up(c) else 'g' for c in r) for r in rows], floor_kinds={'g': 'grass'},
                heights=[[round(100 * (high if c == '#' else low)) for c in r] for r in rows])
    monkeypatch.setattr(made_ground, 'surface', lambda z, t: dict(half))
    return zone


def line_points(zone, end):
    faces = made_ground.faces(zone, TOPS, lambda role: 'grass')
    return {(round(line[end][0], 3), round(line[end][2], 3)) for role, ss in faces.items() if role.startswith('course_') for s in ss for line in s}


def test_a_rock_flank_one_cell_long_is_one_slanting_face_with_its_two_corners(monkeypatch):
    zone = two_tops(monkeypatch, JOG)
    feet, crests = line_points(zone, 0), line_points(zone, -1)
    assert (3.0, 3.0) not in feet, 'the flank one cell long still stands in its inner corner'
    between = lambda points: sorted(c for c in points if 2.5 <= c[0] <= 3.5 and 2.5 <= c[1] <= 3.5)
    for points, on in ((crests, 6.0), (feet, 5.5)):
        got = between(points)
        assert len(got) == 3 and all(abs(c[0] + c[1] - on) < 1e-3 for c in got), ('the face does not run straight from flank to flank', on, got)


def test_a_slanting_shoulder_shares_every_edge_and_a_square_mass_keeps_its_corners(monkeypatch):
    for rows in (JOG, ['.......', '.......', '.###...', '.####..', '.####..', '.......'],
                 ['.......', '.#####.', '.#####.', '.##.##.', '.......'], ['.......', '..####.', '..####.', '..####.', '.......']):
        for high, low in ((2.5, 1.0), (2.0, 1.0), (1.5, 1.0), (4.0, 1.0)):
            zone = two_tops(monkeypatch, rows, high, low)
            for row in (None, lambda role: 'grass'):
                left = holes(zone, (0.3, 0.3, len(rows[0]) - 0.3, len(rows) - 0.3), row)
                assert not left, (rows, high, left[:3])
            assert not tall_on_one_foot(zone), (rows, high)
    square = two_tops(monkeypatch, ['.......', '..####.', '..####.', '..####.', '.......'])
    half = made_ground.surface(square, TOPS)
    assert not made_ground.round_corners(square, half, made_ground.sides(square, TOPS, half))


def test_a_one_cell_flank_on_a_lawn_keeps_its_corners(monkeypatch):
    zone = two_tops(monkeypatch, JOG, lawn=True)
    half = made_ground.surface(zone, TOPS)
    assert not made_ground.round_corners(zone, half, made_ground.sides(zone, TOPS, half))


def test_a_ladder_s_cell_takes_the_ground_apart_round_it():
    """BUG-5e1a7c22: Ruby Path B4F's ladder cells stood as bare brown squares where the floor is pale."""
    zone = dict(zone='z', kind='cave', cells=['...', '...', '...'], walls=['   '] * 3, heights=[[0] * 3] * 3,
                floor=['eee', 'eUe', 'eee'], floor_kinds={'e': 'pale', 'U': 'ladder_up', 'c': 'cave'})
    up = made_ground.surface(zone, {'r': 1.0})
    assert {up[i, j][1] for i in (2, 3) for j in (2, 3)} == {'pale'}
    pit = dict(zone, cells=['...', '...', '.#.'], floor=['cec', 'eLc', 'c c'], floor_kinds={'e': 'pale', 'L': 'ladder', 'c': 'cave'})
    down = made_ground.surface(pit, {'r': 1.0})      # pale on two sides, plain on one
    assert {down[i, 2][1] for i in (2, 3)} == {'pit'} and {down[i, 3][1] for i in (2, 3)} == {'pale'}
    tie = made_ground.surface(dict(pit, floor=['ccc', 'eLc', 'c c']), {'r': 1.0})      # one pale, one plain: as today
    assert {tie[i, 3][1] for i in (2, 3)} == {'cave'}


def _mt_ember_ridges(**more):
    """Mt. Ember (14..19,24..29) made small: ridge A (tops (2,1), (2,2), (4,0), (4,1)) with its south wall on (2,3), (3,2), (4,2); ridge B
    (top (3,3..5)) a course and a half higher, south and east of it; the walk west."""
    cells = ['.#####', '.#####', '.#####', '.#####', '..####', '..####']
    return dict(zone='z', kind='route', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells],
                tops=['    T ', '  T T ', '  T   ', '   T  ', '   T  ', '   T  '], south_faces=['      ', '      ', '   UU ', ' UU   ', '      ', '      '],
                heights=[[0] * 6] * 3 + [[0, 0, 0, 150, 150, 150]] * 3, floor=[''.join('s' if c == '.' else ' ' for c in r) for r in cells], floor_kinds={'s': 'sand'}, **more)


def test_a_south_wall_under_a_top_takes_nothing_from_a_higher_top_beside_it():
    """BUG-5e1a7c69, Mt. Ember (16,27), rule U2: a lone wedge where the south wall's end took the higher top east of it."""
    zone = made_ground.laid(_mt_ember_ridges())
    tops, faced = made_ground.rock_field(zone)
    assert tops[2, 2] == 1.0 and tops[3, 3] == 2.5, (tops[2, 2], tops[3, 3])
    assert faced[2, 3][0] == 1.0, ('the south wall of the ridge north of it', faced[2, 3])
    half = made_ground.surface(zone, TOPS)
    sides = made_ground.sides(zone, TOPS, half)
    assert not [s for s in sides if s['rock'] and s['turn'] in (90, 270) and abs(s['line'] - 2.0) < 1e-6 and abs(s['high'] - 2.5) < 1e-6 and s['low_role'] == 'rock'], 'no flank of the higher ridge on the lower top'
    cut = made_ground.round_corners(zone, half, sides)
    assert cut.get((6, 6), ('',))[0] == 'hip' and cut.get((6, 8), ('',))[0] == 'valley', {v: k[0] for v, k in cut.items()}
    faces = _to_its_end(zone, lambda role: 'bare' if role == 'rock' else 'sand' if role == 'sand' else 'grass')
    assert not unshared(triangles(faces), (0.26, 0.26, 5.74, 5.74))
    bare = made_ground.surface(made_ground.laid({k: v for k, v in _mt_ember_ridges().items() if k != 'south_faces'}), TOPS)
    assert all(half[q] == bare[q] for q in half if half[q][1] not in ('rock', 'lid')), 'no walked half cell differs'


_BARE_ROWS = lambda role: 'bare' if role == 'rock' else 'sand' if role == 'sand' else 'grass'
_SOIL, _ROCK = 1 - made_land.MASK_SOIL, 1 - made_land.MASK_GRASS


def _sea_zone(cells, high=81, floor=None, **more):
    heights = [[0 if c == '~' else 81 if c != '#' else high for c in r] for r in cells]
    return dict(kind='route', cells=cells, heights=heights, walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells],
                floor=floor or [''.join('p' if c == '.' else ' ' for c in r) for r in cells], floor_kinds={'p': 'path', 'g': 'grass', 's': 'sand'}, **more)


def _rim_points(zone):
    """[(x, z, the blend row)] of the rim's own pieces, its outline and the way's cells: faces(), way_rim(), model_of() to its end."""
    zone = made_ground.laid(made_water.under_rocks(zone))
    shapes, half, way = made_ground.faces(zone, TOPS, _BARE_ROWS), made_ground.surface(zone, TOPS), {}
    made_ground.rock_field(zone, way)
    shapes, own = made_ground.way_rim(shapes, half, {c: 'rim_beach' if g == 'sand' else 'rim_way' for c, g in way.items()})
    rows = {3: [(0.5, 0.0, 0.0), (0.0, 0.5, 0.0)], 5: [(0.0, 0.0, 0.5), (0.0, 0.0, _SOIL)], 7: ()}      # the way's own rows: its soil whole
    out, line = [], set()
    for role, (points, _) in own.items():
        line |= points
        mesh = made_ground.model_of({role: shapes[role]}, {role: (0, rows, 0.5)}, dict(textures=[], materials=[]), own=own)['meshes'][0]
        out += [(round(p[0] / 100, 4), round(p[2] / 100, 4), round(p[9], 4)) for p in struct.iter_unpack('<10f4B', mesh['data'])]
    return out, line, way


def test_the_rim_wears_its_rock_whole_from_its_band_to_its_crest():
    """BUG-5e1a7c25 (rule E): the outer half of every rim cell lay in the way's own soil: a tan strip between the pale rim and the edge."""
    sand = dict(kind='route', cells=['.....', '...#.', '...#.', '...#.', '.....'], heights=[[31] * 5] + [[181, 181, 181, 181, 31]] * 3 + [[31] * 5],
                walls=['     ', '   r ', '   r ', '   r ', '     '], floor=['ggggg', 'sss g', 'sss g', 'sss g', 'ggggg'], floor_kinds={'g': 'grass', 's': 'sand'})
    water = _sea_zone(['~~~~~', '~#...', '~#...', '~###.', '~~~#.', '~~~#.'])
    for name, zone in (('a path over water', water), ('a sand way over a lawn', sand)):
        points, line, way = _rim_points(zone)
        assert points and line and way, name
        away = lambda x, z: min(math.hypot(x - a, z - b) for a, b in line)
        soil = sorted({(x, z) for x, z, row in points if away(x, z) > 0.5 - 1e-6 and abs(row - _ROCK) > 1e-4})
        assert not soil, (name, 'the rim past its band wears', sorted({row for x, z, row in points if (x, z) in soil}), 'at', soil[:6])
        assert any(abs(row - _SOIL) < 1e-4 for _, _, row in points), (name, "the way's soil stands on the outline")


def test_a_path_s_own_faces_keep_the_way_s_rows():
    """Guard (rule E): a role with no outline of its own keeps its plain rows past its leaf band."""
    q = [(0.0, 0.81, 0.0), (0.0, 0.81, 1.0), (1.0, 0.81, 1.0), (1.0, 0.81, 0.0)]
    rows = {3: [(0.5, 0.0, 0.0), (0.0, 0.5, 0.0)], 5: [(0.0, 0.0, 0.5), (0.0, 0.0, _SOIL)], 7: ()}
    mesh = made_ground.model_of({'path': [q]}, {'path': (0, rows, 0.5)}, dict(textures=[], materials=[]), rim={(5.0, 5.0)})['meshes'][0]
    assert {round(p[9], 4) for p in struct.iter_unpack('<10f4B', mesh['data'])} == {round(_SOIL, 4)}


_LAWN_RIM = ['~~~~~~~~', '~######~', '~......~', '~......~', '~~~~~~~~']


def _lawn_rim(marked=True):
    lawn = [''.join('g' if c == '.' else ' ' for c in r) for r in _LAWN_RIM]
    more = dict(rim_rock=['        ', ' RRRRRR ', '        ', '        ', '        ']) if marked else {}
    return made_ground.laid(made_water.under_rocks(_sea_zone(_LAWN_RIM, floor=lawn, slants=[[1, 1, 1], [6, 1, -1]], **more)))


def test_fire_red_s_rim_rock_between_lawn_and_sea_wears_rock():
    """BUG-5e1a7c25, Memorial Pillar (6,38), rule R: FireRed's 0x10F between the lawn and the sea lay as lawn: no rim at all."""
    zone = _lawn_rim()
    _, faced = made_ground.rock_field(zone)
    assert [faced[c] for c in ((2, 1), (3, 1), (4, 1), (5, 1))] == [(0.81, 'rock')] * 4, [faced[c] for c in ((2, 1), (3, 1), (4, 1), (5, 1))]
    half, plain = made_ground.surface(zone, TOPS), made_ground.surface(_lawn_rim(False), TOPS)
    assert half[3, 3][1] == half[12, 3][1] == 'rock', ('the cut corners\' land quarters wear', half[3, 3], half[12, 3])
    assert all(half[q] == plain[q] for q in half if _LAWN_RIM[q[1] // 2][q[0] // 2] == '.'), 'no walked half cell changes'
    assert not unshared(triangles(_to_its_end(zone, _BARE_ROWS)), (0.3, 0.3, 7.7, 4.7)), 'every edge shared, the roles laid to their end (R3)'


def test_a_rim_s_cut_corner_beside_a_walked_lawn_wears_rock_and_a_slanting_coast_s_keeps_its_lawn():
    """0x117 between lawn and sea (rule R); a slanting coast's cell (no mark) keeps the lawn behind it: Birth Island (15,6), seen right."""
    cells = ['~~~~', '~#..', '~...']
    lawn = [''.join('g' if c == '.' else ' ' for c in r) for r in cells]
    cut = made_ground.surface(made_ground.laid(made_water.under_rocks(_sea_zone(cells, floor=lawn, slants=[[1, 1, 1]], rim_rock=['    ', ' R  ', '    ']))), TOPS)
    assert cut[3, 3] == (0.81, 'rock'), cut[3, 3]
    coast = made_ground.surface(made_ground.laid(made_water.under_rocks(_sea_zone(cells, floor=lawn, slants=[[1, 1, 1]]))), TOPS)
    assert coast[3, 3] == (0.81, 'grass'), coast[3, 3]
    assert all(cut[q] == coast[q] for q in cut if q != (3, 3))


def test_what_was_seen_right_stands_as_it_is():
    """Guards: (a) (29,48)'s form, a south wall's end with no top north of it; (b) Safari Zone East: out of doors the camera's step keeps
    the line at the cell's north edge; (c) Icefall B1F (21,8): a cave wall one cell thick keeps that line too."""
    cells = ['....', '.###', '.###', '.###']
    stair = dict(zone='z', kind='route', cells=cells, walls=[''.join('r' if c == '#' else ' ' for c in r) for r in cells], tops=['    ', '   T', '   T', '   T'],
                 south_faces=['    ', ' U  ', '    ', '    '], heights=[[0] * 4 for _ in cells], floor=[''.join('s' if c == '.' else ' ' for c in r) for r in cells], floor_kinds={'s': 'sand'})
    assert made_ground.rock_field(made_ground.laid(stair)) == made_ground.rock_field(made_ground.laid(dict(stair, south_faces=None)))
    cells = ['.....', '.....', '#####', '#####']
    way = dict(zone='z', kind='route', cells=cells, walls=['     ', '     ', 'rrrrr', 'rrrrr'], heights=[[0] * 5 for _ in cells], floor=['ppppp', 'ppppp', '     ', '     '], floor_kinds={'p': 'path'})
    plain = made_ground.surface(made_ground.laid(way), TOPS)
    seen = made_ground.surface(dict(made_ground.laid(way), stood=[(2, 1)], pitch=32), TOPS)
    cap = math.floor(0.5 * math.tan(math.radians(32)) * 100) / 100
    assert plain[4, 4][0] > cap and {seen[i, 4][0] for i in range(10)} == {cap}, (plain[4, 4], sorted({seen[i, 4][0] for i in range(10)}), cap)
    thin = dict(kind='cave', cells=['#####', '##.##', '#####', '.....'], heights=[[0] * 5 for _ in range(4)], walls=['rrrrr'] * 3 + ['     '], stood=[(2, 1)], pitch=46)
    assert made_ground.surface(thin, TOPS)[4, 4][0] == 0.51


def _turning_terrace(foot=True):
    """MT. EMBER (BUG-5e1a7bc1): a terrace that turns by a corner. Its south strip stands between the walk at its foot (1.50, west) and a
    higher sand walk at its head (3.00, east); its north piece has the 1.50 walk alone."""
    cells = ['#######',
             '.######',
             '.######',
             '.###.#.' if not foot else '.####..',
             '.####..',
             '.####..',
             '#######']
    if not foot:
        cells = [row if z < 3 else '#' + row[1:] for z, row in enumerate(cells)]
    heights = [[150, 150, 150, 300, 300, 300, 300] for _ in cells]
    marked = [[' '] * 7 for _ in cells]
    for x, z in ((2, 1), (2, 2)):
        marked[z][x], heights[z][x] = 'T', 150
    for x, z in ((3, 3), (3, 4), (3, 5)):
        marked[z][x], heights[z][x] = 'T', 300
    zone = dict(cells=cells, heights=heights, tops=[''.join(r) for r in marked])
    return zone, {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#'}


def test_one_terrace_that_turns_by_a_corner_stands_at_one_height():
    tops = made_ground.own_tops(*_turning_terrace())
    assert {tops[c] for c in ((2, 1), (2, 2), (3, 3), (3, 4), (3, 5))} == {2.5}, tops
    tops = made_ground.own_tops(*_turning_terrace(foot=False))      # no walk at its foot: as its own walk says
    assert (tops[2, 2], tops[3, 3]) == (2.5, 4.0), tops


def _stepped(faces, water=False):
    """FOUR ISLAND (40,14), BUG-5e1a7bc1: `faces` west faces side by side between the lawn (0.31) or the water and a top (1.81)."""
    low, rows = '~' if water else '.', 5
    row = lambda *parts: [c for part in parts for c in part]
    cells = [row([low], '#' * faces, '###') for _ in range(rows)]
    return dict(kind='route', cells=[''.join(r) for r in cells], walls=['r' * (faces + 4)] * rows, heights=[[31] * (faces + 1) + [81] * 3 for _ in range(rows)],
                tops=[' ' * (faces + 1) + 'TTT'] * rows, band_faces=[' ' + 'W' * faces + '   '] * rows, south_faces=[' ' * (faces + 4)] * rows)


def _turning():
    """A wall of three faces whose line turns: three west faces (columns 1 to 3), three south-wall rows (3 to 5), the turns between."""
    return dict(kind='route', walls=['rrrrrrr'] * 7,
                cells=['.######', '.######', '.######', '.######', '.######', '.######', '.......'],
                heights=[],
                tops=['    TTT'] * 3 + ['       '] * 4,
                band_faces=[' WWW   '] * 3 + [' WW    ', ' W     ', '       ', '       '],
                south_faces=['       '] * 3 + ['    UUU', '   UUUU', '  UUUUU', '       '])


def _heights_of(zone, cells):
    tops, faces = made_ground.rock_field(zone)
    return [tops[c] if c in tops else faces[c][0] for c in cells]


def test_three_faces_side_by_side_are_steps_to_the_top():
    assert _heights_of(_stepped(3), [(1, 2), (2, 2), (3, 2), (4, 2)]) == [0.81, 1.31, 1.81, 1.81]
    assert _heights_of(_stepped(2), [(1, 2), (2, 2), (3, 2)]) == [1.81, 1.81, 1.81], 'two faces: as they were seen right'


def test_steps_from_water_count_its_land_s_height():
    got = _heights_of(_stepped(3, water=True), [(1, 2), (2, 2), (3, 2)])
    foot = round(0.31 + made_ground.added_cells.BANK / made_ground.UNITS, 4)
    assert got[-1] == 1.81 and foot < got[0] < got[1] < got[2], got


def test_a_stepped_wall_s_line_has_one_height_round_its_turn():
    zone = _turning()
    zone['heights'] = [[31] * 4 + [81] * 3 if z < 3 else [31] * 7 for z in range(7)]
    # each line: the west face k cells in from the walk, its turn, and the south face k rows up from the walk
    for k, high in ((1, 0.81), (2, 1.31), (3, 1.81)):
        line = [(k, 1), (k, 6 - k), (5, 6 - k)]
        assert _heights_of(zone, line) == [high] * 3, (k, line)



def test_a_step_beside_a_wall_that_kept_its_height_is_no_pit():
    tops, out = {}, {(0, 0): (1.81, 'rock'), (1, 0): (0.81, 'rock'), (2, 0): (1.31, 'rock')}
    made_ground.unpitted(tops, out, {(1, 0)})
    assert out[1, 0][0] == 1.31, 'raised to the lower of its two facing sides'


def test_a_face_with_rock_at_its_own_height_on_two_sides_wears_rock():
    """MT. EMBER (12,34), BUG-5e1a7bc1: a square of lawn on top of the wall."""
    tops = {(1, 0): 1.81}
    out = {(0, 0): (1.81, 'rock'), (1, 1): (1.81, 'ground'), (2, 1): (1.81, 'rock'), (5, 5): (1.81, 'sand'), (6, 5): (1.81, 'rock'),
           (5, 6): (0.81, 'rock')}
    made_ground.worn_rock(tops, out)
    assert out[1, 1] == (1.81, 'rock'), 'a top north of it and rock east'
    assert out[5, 5] == (1.81, 'sand'), 'one side only: it continues its ground'


def test_a_wall_of_two_faces_a_stepped_wall_runs_into_stays_as_seen():
    """D-2353, BUG-5e1a7bc1: two faces stand as one side, also where they lie in one column with a wall of three (SEVAULT: 101 of the 358
    cells first moved were rows of one or two faces)."""
    rows = [3, 3, 3, 2, 2]      # faces west of the top, row by row: a wall of three that narrows to two
    zone = dict(kind='route', cells=['.' * (4 - n) + '#' * n + '###' for n in rows], walls=['rrrrrrr'] * 5,
                heights=[[31] * 4 + [81] * 3 for _ in rows], tops=['    TTT'] * 5,
                band_faces=[' ' * (4 - n) + 'W' * n + '   ' for n in rows], south_faces=[' ' * 7] * 5)
    assert _heights_of(zone, [(1, 2), (2, 2), (3, 2)]) == [0.81, 1.31, 1.81]
    assert _heights_of(zone, [(2, 3), (3, 3), (2, 4), (3, 4)]) == [1.81] * 4
