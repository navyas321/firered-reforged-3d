"""The open-air cliff rule of an added town or route: rock is the side of a height step, a flight climbs half a cell a cell."""
import struct

import added_cells
import made_edges
import made_ground
import make_zone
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


def rows_of(half_only=False):
    """A made-up set of cuts: each names its row, its part and its length."""
    cuts = lambda part: {n: [('%s%s' % (part, n), 0.0)] for n in (4, 2, 1, 0.5)}
    grass = dict(whole=cuts('whole'), half=cuts('half'), wall=cuts('wall'), whole_corner=('whole_c', 0.0), half_corner=('half_c', 0.0), wall_corner=('wall_c', 0.0))
    return dict(grass=grass, sand=dict(half=cuts('sand'), wall=cuts('sandwall')))


def courses(cells, heights, **more):
    zone = dict(ground(cells, heights), **more)
    got = make_zone.cliff_courses(zone, dict(cliffs=rows_of(), cliff_sets={}))
    assert all(r['scale'] == [1, 1, 1] for r in got), got      # never a stretched course, nor a squeezed length
    return got


def test_the_cliff_row_is_by_the_ground_on_top_then_the_tileset():
    sets = {'sevii_islands_67': 'bare', 'mt_ember_exterior': 'bare'}
    row = lambda role, tileset, zone='z': make_zone.cliff_row(role, dict(zone=zone, tileset=tileset), sets)
    assert [row('sand', 'sevii_islands_67'), row('rock', 'fuchsia_city'), row('lid', 'sevii_islands_67'), row('grass', 'sevii_islands_123'),
            row('lid', 'sevii_islands_123', 'mt_ember_exterior')] == ['sand', 'bare', 'bare', 'grass', 'bare']


def test_a_side_wears_whole_courses_and_never_a_stretched_one():
    for height, want in ((0.5, [('half', 31)]), (1.0, [('whole', 31)]), (1.5, [('whole', 31), ('half', 131)]), (2.0, [('whole', 31), ('whole', 131)])):
        top = 31 + int(height * 100)
        got = courses(['.', '#', '.'], [[top], [top], [31]])
        assert sorted((r['model'].rstrip('1'), round(r['at'][1] * 100)) for r in got if r['turn'] == 0) == sorted(want), height


def test_no_course_stands_in_water():
    got = courses(['.#~'], [[131, 131, 0]])
    east = sorted((r['model'], r['at'][1], r['at'][0]) for r in got if r['turn'] == 90)
    assert east == [('wall1', -0.69, 2.2), ('whole1', 0.31, 1.65)], east      # the upright wall's top on the land's height, 0.2 out; a course on it


def test_half_a_cell_of_run_takes_a_cut_length():
    zone = ground(['.', '.'], [[81], [31]])
    half = dict(cell=(0, 0), turn=0, line=1.0, start=0.0, length=0.5, low=0.31, high=0.81, low_role='grass', high_role='grass', foot=0.31, lean=0)
    got = make_zone.courses_on([half], zone, dict(cliffs=rows_of(), cliff_sets={}))
    assert [(r['model'], r['scale']) for r in got] == [('half0.5', [1, 1, 1])]


def test_a_ledge_wears_one_half_course():
    got = courses(['..', '..'], [[81, 81], [31, 31]])
    assert [(r['model'], r['at'], r['turn']) for r in got] == [('half2', [1.0, 0.31, 1.0], 0)]


def test_the_waterfall_s_side_has_no_course_behind_it():
    zone = ground(['.', '.', '~'], [[231], [131], [0]])
    zone.update(floor=['g', 'a', 'g'], floor_kinds={'g': 'grass', 'a': 'waterfall'})
    got = make_zone.cliff_courses(zone, dict(cliffs=rows_of(), cliff_sets={}))
    assert not [r for r in got if r['turn'] == 0 and r['at'][2] == 2.0]


def test_a_flight_wears_let_s_go_s_stair_a_cell():
    zone = ground(['..', '..', '..', '..'], [[131, 131], [106, 106], [56, 56], [31, 31]])
    zone.update(floor=['gg', 'xx', 'xx', 'gg'], floor_kinds={'g': 'grass', 'x': 'stairs'})
    cuts = {part: (part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}
    got = make_zone.stair_pieces(zone, cuts)
    assert sorted((r['model'], r['at'], r['scale']) for r in got) == [
        ('left', [0.4, 0.32, 2.5], [1, 1, 1]), ('left', [0.4, 0.82, 1.5], [1, 1, 1]),
        ('right', [1.6, 0.32, 2.5], [1, 1, 1]), ('right', [1.6, 0.82, 1.5], [1, 1, 1])]


def test_a_rock_border_goes_on_rising_past_the_edge(monkeypatch):
    zone = dict(ground(['.....', '#####', '#####'], [[31] * 5] * 3), zone='z', border=['r'] * 4)
    seen = []
    monkeypatch.setattr(make_zone, 'dressed', lambda ring, dress: seen.append(ring) or [])
    make_zone.bordered(zone, 'tile', None, dict(floor={}, wall='wall'))
    reach = make_zone.skirt.BORDER_REACH
    column = [seen[0]['heights'][reach + z][reach + 2] for z in range(3, 9)]      # south of the middle column, outwards
    assert column == [31 + 100, 31 + 150, 31 + 200, 31 + 200, 31 + 200, 31 + 200], column      # steps 3, 4, 5 and on


def test_a_course_cut_leaves_the_ground_at_its_foot_behind():
    model = two_courses()
    flat = [(0, 0, 3.0), (1, 0, 3.0), (0, 0, 2.4)]
    data = b''.join(struct.pack('<6f', *[v * 100 for v in p], 0, 0, 1) for p in flat * 1)
    model['meshes'].append(dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=model['meshes'][0]['attrs'], data=data))
    model['groups'].append(dict(bone=0, mesh=len(model['meshes']) - 1))
    (cut, _), = made_edges.course(model, placed, 'cliff03_com', 2, 1, 1.0)
    assert not [p for _, p in kept(cut) if p[2] > 2.7]


def test_a_course_cut_leaves_its_flat_top_to_the_made_ground():
    """The donor's grass cap on a course lay half a cell back: stacked, and at corners, it stood out in flat blades. The made ground is the top."""
    model = two_courses()
    cap = [(0, 1, 2.0), (1, 1, 2.0), (0, 1, 1.45)]
    data = b''.join(struct.pack('<6f', *[v * 100 for v in p], 0, 1, 0) for p in cap)
    model['meshes'].append(dict(polys=[dict(material=0, faces=[0, 1, 2])], attrs=model['meshes'][0]['attrs'], data=data))
    model['groups'].append(dict(bone=0, mesh=len(model['meshes']) - 1))
    (cut, _), = made_edges.course(model, placed, 'cliff03_com', 2, 1, 1.0)
    assert not [p for _, p in kept(cut) if p[2] < 1.5] and cut['height'] == 1.0


def test_a_wall_length_a_little_short_of_its_cell_still_stands(monkeypatch):
    """Let's Go's sea wall ends short of a whole cell (0.84 of one): held to the courses' width no land by water had its wall."""
    bone = dict(name='part', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    points = [(0, 0, 0), (0.84, 0, 0), (0.84, 1, 0), (0, 0, 0), (0.84, 1, 0), (0, 1, 0)]
    data = b''.join(struct.pack('<6f', *[v * 100 for v in p], 0, 0, 1) for p in points)
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]
    piece = dict(materials=[dict(name='cliff07')], bones=[bone], groups=[dict(bone=0, mesh=0)], height=1.0,
                 meshes=[dict(polys=[dict(material=0, faces=list(range(6)))], attrs=attrs, data=data)])
    monkeypatch.setattr(make_zone, 'edge_source', lambda *a: (piece, None, None, placed))
    monkeypatch.setattr(make_zone, 'edge_model', lambda world, source, found: ('wall', set(), 0.0))
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    monkeypatch.setattr(make_zone.made_edges, 'upright', lambda model, at, name, length, count, high: [(piece, (0.42, 0, 0))] if length == 1 else [])
    monkeypatch.setattr(make_zone.made_edges, 'corner', lambda *a: None)
    rows, _, _ = make_zone.cliff_cuts('', '', '', dict(rows=dict(grass=dict(wall={'from': 'z', 'material': 'cliff07'}))))
    assert rows['grass']['wall'][1], rows
