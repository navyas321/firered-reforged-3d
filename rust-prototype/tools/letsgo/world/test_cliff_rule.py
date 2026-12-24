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


def made_donor(lip=True, skirt=0.12, south=range(6)):
    """A made-up cliff as Let's Go holds one: two courses of one cell over ground at 1.0, south faces in cells 0 to 6 leaning from z 2.5 at the
    foot to 2.0 at the crest, their lowest points dipping `skirt` under the ground; flat ground in front and on the step behind, in triangles two
    cells across; the upper course set back; an outer corner at cell 6 with east faces leaning from x 6.5 to 6.0. Its own material, the
    `edge_` layer, and another cliff's that is not asked for."""
    attrs = [dict(type=0, fmt=0, count=3), dict(type=1, fmt=0, count=3)]

    def mesh(material, triangles):
        points = [p for tri, _ in triangles for p in tri]
        data = b''.join(struct.pack('<6f', *[v * 100 for v in p], *n) for tri, n in triangles for p in tri)
        return dict(polys=[dict(material=material, faces=list(range(len(points))))], attrs=attrs, data=data)

    def quad(a, b, c, d, n):
        return [((a, b, c), n), ((a, c, d), n)]

    def course(low, high, foot, crest, lift=0.0, cells=south):
        ends = [(i, i + 1) for i in cells]
        return [t for x0, x1 in ends for t in quad((x0, low + lift, foot), (x1, low + lift, foot), (x1, high, crest), (x0, high, crest), (0, 0, 1))]
    top = 2.0 if lip else 1.7
    lower = course(1.0 - skirt, top, 2.5, 2.0)
    upper = course(2.0, 3.0, 1.5, 1.0)
    turn = quad((6, 1.0 - skirt, 2.5), (6.5, 1.0 - skirt, 2.5), (6, top, 2.0), (6, top, 2.0), (0, 0, 1))[:1]
    east = [t for z0, z1 in ((0, 1), (1, 2)) for t in quad((6.5, 1.0 - skirt, z1), (6.5, 1.0 - skirt, z0), (6, top, z0), (6, top, z1), (1, 0, 0))]
    east += quad((6.5, 1.0 - skirt, 2.5), (6.5, 1.0 - skirt, 2), (6, top, 2), (6, top, 2), (1, 0, 0))[:1]
    ground = quad((0, 1.0, 3.4), (2, 1.0, 3.4), (2, 1.0, 2.2), (0, 1.0, 2.2), (0, 1, 0)) + quad((2, 2.0, 2.0), (4, 2.0, 2.0), (4, 2.0, 0.6),
                                                                                              (2, 2.0, 0.6), (0, 1, 0))
    meshes = [mesh(0, lower + turn + east), mesh(1, [((tuple((x, y, z + 0.02) for x, y, z in tri)), n) for tri, n in lower]),
              mesh(0, upper), mesh(2, course(1.0, 2.0, 3.4, 3.0)), mesh(0, ground)]
    materials = [dict(name=n, shader='FieldObjectShader') for n in ('cliff03_com', 'edge_cliff03_com', 'cliff01_com')]
    bone = dict(name='part', parent=-1, scale=(1, 1, 1), rot=(0, 0, 0), trans=(0, 0, 0))
    return dict(materials=materials, bones=[bone], groups=[dict(bone=0, mesh=i) for i in range(len(meshes))], meshes=meshes)


placed = lambda bone, v, direction=False: tuple(v) if direction else tuple(c / 100 for c in v)
kept = lambda cut: [(p['material'], tuple(round(c / 100, 3) for c in struct.unpack_from('<3f', m['data'], 24 * v))) for m in cut['meshes'] for p in m['polys'] for v in p['faces']]
triangles = lambda cut: [t for t in zip(*[iter(p for _, p in kept(cut))] * 3)]


def level_ones(cut):
    """The triangles of `cut` that lie within 15 degrees of flat."""
    out = []
    for a, b, c in triangles(cut):
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        size = sum(x * x for x in n) ** 0.5
        if size > 1e-6 and abs(n[1]) > size * 0.966:
            out.append((a, b, c))
    return out


def lengths_of(model, n=2):
    return made_edges.course(model, placed, 'cliff03_com', n, 3, 1.0)


def test_a_course_cut_holds_no_level_face():
    got = lengths_of(made_donor())
    assert got and not [t for cut, _ in got for t in level_ones(cut)]


def test_a_course_cut_starts_at_a_level_not_at_the_lowest_face():
    (cut, at) = lengths_of(made_donor())[0]
    ys = [p[1] for _, p in kept(cut)]
    assert at[1] == 1.0 and cut['height'] == 1.0 and min(ys) >= 0.869 and max(ys) == 2.0      # nothing of the course above or below
    assert abs(at[2] - 2.0) < 0.03      # stood by its crest line


def test_a_band_that_stands_far_from_a_level_is_no_cut():
    assert not [c for c in lengths_of(made_donor(skirt=0.37)) if 0.8 < c[1][1] < 1.2]


def test_a_course_cut_is_no_deeper_than_its_course():
    for cut, (_, _, crest) in lengths_of(made_donor()):
        zs = [p[2] for _, p in kept(cut)]
        assert min(zs) >= crest - 0.011 and max(zs) <= 2.5 + 0.11, (min(zs), max(zs))


def test_a_course_without_its_lip_is_no_cut():
    assert not [c for c in lengths_of(made_donor(lip=False)) if 0.8 < c[1][1] < 1.2]


def test_a_length_that_the_run_ends_inside_is_no_cut():
    assert not [c for c in lengths_of(made_donor(south=range(3)), 4) if 0.8 < c[1][1] < 1.2]


def test_a_course_cut_leaves_out_the_next_turn():
    for cut, _ in lengths_of(made_donor()):
        assert not [t for t in triangles(cut) if len({p[0] for p in t}) == 1]


def test_a_course_cut_carries_its_edge_layer():
    cut, _ = lengths_of(made_donor())[0]
    assert {m for m, _ in kept(cut)} == {0, 1}


def wall_donor():
    """A wall that stands in water, faces at z 2.0 from -1.0 up to 0.0, under a flat ledge and with a slab that leans 0.8 deep in front."""
    model = made_donor()
    attrs = model['meshes'][0]['attrs']
    def part(points, normal):
        data = b''.join(struct.pack('<6f', *[v * 100 for v in p], *normal) for p in points)
        return dict(polys=[dict(material=0, faces=list(range(len(points))))], attrs=attrs, data=data)
    face = [p for i in range(6) for p in ((i, 0, 2), (i + 1, 0, 2), (i + 1, 1, 2), (i, 0, 2), (i + 1, 1, 2), (i, 1, 2))]
    ledge = [(0, 1, 2), (2, 1, 2), (2, 1, 0), (0, 0, 2), (2, 0, 2.8), (2, 0, 2)]
    model['meshes'] = [part(face, (0, 0, 1)), part(ledge, (0, 1, 0))]
    model['groups'] = [dict(bone=0, mesh=0), dict(bone=0, mesh=1)]
    return model


def test_the_water_wall_is_a_face_not_a_box():
    got = made_edges.upright(wall_donor(), placed, 'cliff03_com', 2, 1, 1.0)
    cut, at = got[0]
    zs = [p[2] for _, p in kept(cut)]
    assert max(zs) - min(zs) <= 0.2 and abs(at[2] - 2.0) < 0.01 and cut['height'] == 1.0


def test_a_course_corner_covers_its_own_cell():
    cut, (x, level, z) = made_edges.course_corner(made_donor(), placed, 'cliff03_com', 1.0)
    pts = [p for _, p in kept(cut)]
    assert (x, level) == (6.0, 1.0) and abs(z - 2.0) < 0.02
    assert min(p[0] for p in pts) >= x - 1 - 1e-6 and max(p[0] for p in pts) <= 6.6 + 1e-6
    assert min(p[2] for p in pts) >= z - 1 - 1e-6 and max(p[2] for p in pts) <= 2.6 + 1e-6
    assert not [p for p in pts if p[0] < x - 0.011 and p[2] < z - 0.011]      # nothing behind both crest lines


def test_a_course_corner_holds_no_level_face():
    cut, _ = made_edges.course_corner(made_donor(), placed, 'cliff03_com', 1.0)
    assert not level_ones(cut)


def cut_from(monkeypatch, donor, parts=('whole',)):
    """(make_zone.cliff_cuts of the made-up `donor`, {path: (cut, the point it is stood by)})."""
    stood = {}

    def model(world, source, found):
        uri = 'p%d' % len(stood)
        stood[uri] = found
        return uri, set(), -found[1][1]
    monkeypatch.setattr(make_zone, 'edge_source', lambda *_: (donor, None, None, placed))
    monkeypatch.setattr(make_zone, 'edge_model', model)
    monkeypatch.setattr(make_zone, 'let_go', lambda source: None)
    asked = dict(rows=dict(grass={part: {'from': 'x', 'material': 'cliff03_com'} for part in parts}))
    return make_zone.cliff_cuts(None, None, None, asked)[0], stood


def test_every_cliff_row_has_a_length_of_one_and_of_a_half(monkeypatch):
    donor = made_donor()
    real = made_edges.course
    monkeypatch.setattr(made_edges, 'course', lambda m, p, n, length, count, high, ends=(False, False): real(m, p, n, length, count, high, ends) if length == 2 else [])
    rows, stood = cut_from(monkeypatch, donor)
    lengths = rows['grass']['whole']
    assert {0.5, 1, 2} <= set(lengths)
    for length, pieces in lengths.items():
        xs = [p[0] for _, p in kept(stood[pieces[0][0]][0])]
        assert abs(max(xs) - min(xs) - length) < 0.03, length


def test_a_cut_with_a_skirt_stands_at_the_level_of_one_without(monkeypatch):
    lifts = []
    for skirt_ in (0.12, 0.0):
        with monkeypatch.context() as m:
            rows, _ = cut_from(m, made_donor(skirt=skirt_))
            lifts.append(rows['grass']['whole'][2][0][1])
    assert lifts == [-1.0, -1.0]


def test_a_corner_s_foot_stands_where_its_lengths_feet_stand(monkeypatch):
    rows, stood = cut_from(monkeypatch, made_donor())
    zone = ground(['...', '.#.', '...'], [[31, 31, 31], [31, 131, 31], [31, 31, 31]])
    got = make_zone.cliff_courses(zone, dict(cliffs=rows, cliff_sets={}))

    def world(row):
        cut, (ox, oy, oz) = stood[row['model']]
        turn = row['turn']
        rot = {0: lambda x, z: (x, z), 90: lambda x, z: (z, -x), 180: lambda x, z: (-x, -z), 270: lambda x, z: (-z, x)}[turn]
        return [tuple(a + b for a, b in zip(row['at'], (rot(p[0] - ox, p[2] - oz)[0], p[1] + row['at'][1] * 0 - oy, rot(p[0] - ox, p[2] - oz)[1])))
                for _, p in kept(cut)]
    corners = [r for r in got if stood[r['model']][1][0] == 6.0 and len({p[0] for _, p in kept(stood[r['model']][0])}) > 2 and r['turn'] == 0]
    assert corners, got
    south = max(p[2] for r in got if r['turn'] == 0 for p in world(r))
    assert abs(max(p[2] for r in corners for p in world(r)) - south) <= 0.05


def test_no_course_row_is_squeezed_along_its_run():
    for halves in (1, 3, 5, 6):
        zone = ground(['.' * 4, '.' * 4], [[81] * 4, [31] * 4])
        sides = [dict(cell=(n // 2, 0), turn=0, line=1.0, start=n / 2, length=0.5, low=0.31, high=0.81, low_role='grass', high_role='grass',
                      foot=0.31, lean=0) for n in range(halves)]
        got = make_zone.courses_on(sides, zone, dict(cliffs=rows_of(), cliff_sets={}))
        assert all(r['scale'] == [1, 1, 1] for r in got) and sum(float(r['model'][4:]) for r in got) == halves / 2, got


def rows_of(half_only=False):
    """A made-up set of cuts: each names its row, its part and its length."""
    cuts = lambda part: {n: [('%s%s' % (part, n), 0.0)] for n in (4, 2, 1, 0.5)}
    grass = dict(whole=cuts('whole'), half=cuts('half'), wall=cuts('wall'), whole_corner=('whole_c', 0.0), half_corner=('half_c', 0.0), wall_corner=('wall_c', 0.0))
    return dict(grass=grass, sand=dict(half=cuts('sand'), wall=cuts('sandwall')))


def courses(cells, heights, **more):
    zone = dict(ground(cells, heights), **more)
    got = make_zone.cliff_courses(zone, dict(cliffs=rows_of(), cliff_sets={}))
    assert all(r['scale'][:2] == [1, 1] and 0.5 <= r['scale'][2] <= 1 for r in got), got      # never stretched or squeezed in height or run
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


def inside_cut(ends):
    """The course of two cells of the made donor from x 0 (faces go on past it to x 6), its ends marked."""
    return next(c for c in made_edges.course(made_donor(), placed, 'cliff03_com', 2, 3, 1.0, ends) if c[1][0] == 1.0 and c[1][1] == 1.0)


def test_a_length_at_an_inside_corner_is_cut_on_the_diagonal():
    cut, (mx, level, crest) = inside_cut((False, True))      # the east end stands at an inside corner
    points = [p for _, p in kept(cut)]
    assert (mx, level) == (1.0, 1.0) and abs(crest - 2.0) < 0.03
    assert abs(max(p[0] for p in points if p[1] >= 1.99) - 2.5) < 0.03      # the crest runs a lean longer than the foot
    assert max(p[0] for p in points if p[2] >= 2.49) <= 2.03
    assert all(p[0] + p[2] <= 4.52 + 0.01 for p in points)      # on the plane through the foot corner (2, 2.5)


def test_two_mitred_lengths_leave_no_wedge():
    """One length's east end and another's west end, turned a quarter and stood at one foot corner, lie on the one diagonal plane."""
    wide = made_donor(south=range(-2, 6))
    for ends, way in (((False, True), 1), ((True, False), -1)):
        cut, (mx, _, _) = made_edges.course(wide, placed, 'cliff03_com', 2, 3, 1.0, ends)[0]
        assert abs(max(way * (p[0] - (mx + way)) + (p[2] - 2.52) for _, p in kept(cut))) <= 0.03, ends


def test_courses_stood_back_from_their_lines_still_know_an_inside_corner():
    """A rock that turns: its south side's courses and its west side's end in a mitre, though each stands back from its own line."""
    cuts = rows_of()
    cuts['grass']['whole_inside'] = {end: {n: [('mitre%s%s' % (end, n), 0.0)] for n in (1, 0.5)} for end in ('west', 'east', 'both')}
    zone = ground(['...', '##.', '.#.'], [[31] * 3, [131, 131, 31], [31, 131, 31]])
    got = make_zone.courses_on(made_ground.sides(zone, TOPS), zone, dict(cliffs=cuts, cliff_sets={}))
    assert any(r['model'].startswith('mitre') for r in got), got


def tall(high, lean=0.5):
    """The courses on one side from 0.31 up to `high` with `lean` of rock to stand in."""
    zone = ground(['.'], [[31]])
    side = dict(cell=(0, 0), turn=0, line=1.0, start=0.0, length=1.0, low=0.31, high=high, low_role='grass', high_role='grass', foot=0.31, lean=lean)
    return sorted(make_zone.courses_on([side], zone, dict(cliffs=rows_of(), cliff_sets={})), key=lambda r: r['at'][1])


def test_the_courses_of_a_tall_side_step_back_and_none_hangs():
    """A side of two courses with half a cell to lean in: each as deep as a quarter cell, the second's foot on the first's crest line."""
    low, high = tall(2.31)
    own = 0.5      # the depth of a whole course of one cell
    assert [r['scale'] for r in (low, high)] == [[1, 1, 0.5]] * 2
    assert abs(high['at'][2] + own * high['scale'][2] - low['at'][2]) <= 0.02, (low['at'], high['at'])
    (one,) = tall(1.31)
    assert one['scale'] == [1, 1, 1] and abs(one['at'][2] - 0.65) < 0.001      # a single course stands where it stood


def test_a_course_is_never_drawn_under_half_its_depth():
    got = tall(3.31)      # three courses would be a third as deep each: none is stood
    assert not got, got
    assert [r['scale'][2] for r in tall(1.81)] == [0.5, 1.0]      # a whole and a half share a quarter cell each


def test_a_step_with_sand_on_top_wears_the_bare_course_and_the_sand_wall():
    cuts = rows_of()
    cuts['bare'] = dict(cuts['grass'], whole={n: [('bare%s' % n, 0.0)] for n in (4, 2, 1, 0.5)}, half={n: [('barehalf%s' % n, 0.0)] for n in (4, 2, 1, 0.5)})
    zone = ground(['.', '#', '~'], [[131], [131], [0]])
    zone.update(floor=['s', ' ', ' '], floor_kinds={'s': 'sand'})
    side = dict(cell=(0, 0), turn=0, line=1.0, start=0.0, length=1.0, low=-0.4, high=1.31, low_role='bed', high_role='sand', foot=-0.4, lean=0.5)
    got = sorted(r['model'] for r in make_zone.courses_on([side], zone, dict(cliffs=cuts, cliff_sets={})))
    assert got == ['bare1', 'sandwall1'], got


def test_a_cave_s_length_can_be_mitred_at_an_inside_corner():
    """A cave's course is cut whole-height (no `high`): with an end marked, its crest runs a lean past it, on the diagonal."""
    wide = made_donor(south=range(-2, 6))
    cut, (mx, level, _) = made_edges.straights(wide, placed, ('cliff03_com', 'edge_cliff03_com'), 1, 1, ends=(False, True))[0]
    east = mx + 0.5
    points = [p for _, p in kept(cut) if level - 0.2 <= p[1] <= level + 1.01]
    assert max(p[0] for p in points if p[1] >= level + 0.99) > east + 0.4, 'the crest goes on past the end'
    assert all(p[0] + p[2] <= east + 2.52 + 0.03 for p in points), 'cut on the plane through the foot corner'


def test_a_cave_s_wall_takes_the_mitred_cut_at_an_inside_corner():
    zone = dict(zone='z', kind='cave', width=4, height=4, cells=['####', '##.#', '#..#', '####'],
                walls=['rrrr', 'rr r', 'r  r', 'rrrr'], heights=[[0] * 4 for _ in range(4)], spots=[dict(cell=[1, 2])])
    cuts = lambda name: [(name, 0.0)]
    edge = dict(lengths={2: cuts('two'), 1: cuts('one')}, top=1.0, inside={end: cuts('mitre_' + end) for end in ('west', 'east', 'both')})
    got = make_zone.rock_on_sides(zone, {'edges': {'r': edge}}, edge, 'r', {(x, z): 'r' for z, row in enumerate(zone['walls']) for x, c in enumerate(row) if c == 'r'}, ())
    assert any(r['model'].startswith('mitre') for r in got), [(r['model'], r['at'], r['turn']) for r in got]
