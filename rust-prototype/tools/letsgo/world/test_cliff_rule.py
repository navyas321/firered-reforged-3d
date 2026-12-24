"""The open-air cliff rule of an added town or route: rock is the side of a height step, a flight climbs half a cell a cell."""
import struct

import added_cells
import made_edges
import made_ground
from test_added_cells import STAIRS, place, zone

TOPS = {'r': 1.0}


def test_a_flight_climbs_half_a_cell_for_each_of_its_cells():
    one = added_cells.table(place(['XX XX'] * 3, {(2, 1): STAIRS}), zone(['##.##'] * 3))
    two = added_cells.table(place(['XX XX'] * 4, {(2, 1): STAIRS, (2, 2): STAIRS}), zone(['##.##'] * 4))
    assert one['heights'][0][2] - one['heights'][2][2] == 50
    assert two['heights'][0][2] - two['heights'][3][2] == 100
    cave = added_cells.table(place(['XX XX'] * 3, {(2, 1): STAIRS}), zone(['##.##'] * 3, 'cave'))
    assert cave['heights'][0][2] - cave['heights'][2][2] == 100      # a cave's flight stays a whole step


def ground(cells, heights):
    """A route on a made-up cell table: every '#' is rock."""
    return {'kind': 'route', 'width': len(cells[0]), 'height': len(cells), 'cells': list(cells), 'heights': heights,
            'walls': [''.join('r' if c == '#' else ' ' for c in row) for row in cells],
            'floor': [''.join(' ' if c == '#' else 'g' for c in row) for row in cells], 'floor_kinds': {'g': 'grass'}}


def test_a_rock_rim_between_two_heights_is_flat():
    for row, heights in (('.#.', [131, 131, 31]), ('.#~', [131, 131, 0])):
        half = made_ground.surface(ground([row], [heights]), TOPS)
        assert half[2, 0] == half[3, 1] == (1.31, 'grass'), row


def test_rock_alone_rises_in_let_s_go_s_steps():
    cells = ['.' * 11] + ['.' + '#' * 9 + '.'] * 9 + ['.' * 11]
    half = made_ground.surface(ground(cells, [[31] * 11 for _ in cells]), TOPS)
    assert [half[2 * n, 10] for n in range(1, 6)] == [(round(0.31 + rise, 4), 'lid') for rise in (0.5, 1.5, 2.0, 2.5, 3.0)]


def test_a_wide_face_is_not_a_ridge():
    cells = ['.' * 9] + ['#' * 9] * 4 + ['.' * 9]
    heights = [[131] * 9] * 3 + [[31] * 9] * 3
    half = made_ground.surface(ground(cells, heights), TOPS)
    assert max(h for h, _ in half.values()) == 1.31


def test_an_open_air_rock_side_leans_back_half_its_height():
    leans = lambda zone: {(s['high'] - s['low'], s['lean']) for s in made_ground.sides(zone, TOPS) if s['turn'] == 0 and s['low_role'] != 'out'}
    assert leans(ground(['.', '#', '.'], [[131], [131], [81]])) == {(0.5, 0.25)}
    assert leans(ground(['.', '#', '.'], [[131], [131], [31]])) == {(1.0, 0.5)}
    assert leans(ground(['.', '.'], [[81], [31]])) == {(0.5, 0)}      # a ledge: its high cell is walked
    top = [p for q in made_ground.faces(ground(['.', '#', '.'], [[131], [131], [81]]), TOPS)['grass'] for p in q if p[1] == 1.31]
    assert max(p[2] for p in top) == 1.75      # the rim's top ends a quarter cell back from the cell's line at z 2


def test_an_open_air_flight_is_a_slope_half_a_cell_a_cell():
    zone = ground(['.', '.', '.', '.'], [[131], [106], [56], [31]])
    zone.update(floor=['g', 'x', 'x', 'g'], floor_kinds={'g': 'grass', 'x': 'stairs'})
    faces = made_ground.faces(zone, TOPS)
    assert not {'stairs', 'nose'} & set(faces)
    at_line = lambda z: {p[1] for q in faces['grass'] for p in q if p[2] == z}
    assert [at_line(z) for z in (1, 2, 3)] == [{1.31}, {0.81}, {0.31}]


def two_courses():
    """A made-up cliff of two courses of one cell, south faces over six cells: each leans from z 2.4 at its foot to 2.0 at its top, the upper
    one set back to z 1.6. Its own material, the `edge_` layer over it, and another cliff's that is not asked for."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]

    def mesh(material, low, foot_z, top_z):
        points = []
        for i in range(6):
            a, b, c, d = (i, low, foot_z), (i + 1, low, foot_z), (i + 1, low + 1, top_z), (i, low + 1, top_z)
            points += [a, b, c, a, c, d]
        data = b''.join(struct.pack('<6f', *[v * 100 for v in p], 0, 0, 1) for p in points)
        return dict(polys=[dict(material=material, faces=list(range(len(points))))], attrs=attrs, data=data)
    meshes = [mesh(0, 0, 2.4, 2.0), mesh(1, 0, 2.45, 2.05), mesh(0, 1, 2.0, 1.6), mesh(2, 0, 3.4, 3.0)]
    materials = [dict(name=n, shader='FieldObjectShader') for n in ('cliff03_com', 'edge_cliff03_com', 'cliff01_com')]
    bone = dict(name='part', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    return dict(materials=materials, bones=[bone], groups=[dict(bone=0, mesh=i) for i in range(4)], meshes=meshes)


placed = lambda bone, v, direction=False: tuple(v) if direction else tuple(c / 100 for c in v)
kept = lambda cut: [(p['material'], tuple(round(c / 100, 3) for c in struct.unpack_from('<3f', m['data'], 24 * v))) for m in cut['meshes'] for p in m['polys'] for v in p['faces']]


def test_a_course_cut_is_one_course_high():
    (cut, at), = made_edges.course(two_courses(), placed, 'cliff03_com', 2, 1, 1.0)
    ys = [p[1] for _, p in kept(cut)]
    assert cut['height'] == 1.0 and min(ys) == at[1] == 0 and max(ys) == 1.0      # its lip is in it, nothing of the course above
    assert abs(at[2] - 2.025) < 0.01      # stood by its top line


def test_a_course_cut_carries_its_edge_layer():
    (cut, _), = made_edges.course(two_courses(), placed, 'cliff03_com', 2, 1, 1.0)
    assert {m for m, _ in kept(cut)} == {0, 1}


def test_the_water_wall_is_cut_upright():
    (cut, at), = made_edges.upright(two_courses(), placed, 'cliff03_com', 2, 1, 1.0)
    assert abs(at[2] - 2.225) < 0.01 and cut['height'] == 1.0      # by the line of its own faces, not by its top's
