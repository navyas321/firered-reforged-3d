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


def test_a_rock_rim_between_two_heights_is_one_slope():
    for row, heights in (('.#.', [131, 131, 31]), ('.#~', [131, 131, 0])):
        half = made_ground.surface(ground([row], [heights]), TOPS)
        assert half[2, 0] == (1.06, 'face') and half[3, 1] == (0.56, 'face'), row


def test_a_wide_face_is_not_a_ridge():
    cells = ['.' * 9] + ['#' * 9] * 4 + ['.' * 9]
    heights = [[131] * 9] * 3 + [[31] * 9] * 3
    half = made_ground.surface(ground(cells, heights), TOPS)
    assert max(h for h, _ in half.values()) == 1.31


def test_an_open_air_rock_side_leans_back_half_its_height():
    leans = lambda zone: {(s['high'] - s['low'], s['lean']) for s in made_ground.sides(zone, TOPS) if s['turn'] == 0 and s['low_role'] != 'out'}
    top = dict(ground(['.', '#', '.'], [[81], [81], [31]]), tops=[' ', 'T', ' '])      # a top a course over its walk
    assert leans(top) == {(1.5, 0.5)}      # over the lower walk, from the top at 1.81
    assert leans(ground(['.', '.'], [[81], [31]])) == {(0.5, 0)}      # a ledge: its high cell is walked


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


def test_the_cliff_row_is_by_the_ground_on_top_then_the_tileset():
    sets = {'sevii_islands_67': 'bare', 'mt_ember_exterior': 'bare'}
    row = lambda role, tileset, zone='z': make_zone.cliff_row(role, dict(zone=zone, tileset=tileset), sets)
    assert [row('sand', 'sevii_islands_67'), row('rock', 'fuchsia_city'), row('lid', 'sevii_islands_67'), row('grass', 'sevii_islands_123'),
            row('lid', 'sevii_islands_123', 'mt_ember_exterior')] == ['sand', 'bare', 'bare', 'grass', 'bare']


def test_a_flight_wears_let_s_go_s_stair_a_cell():
    zone = ground(['..', '..', '..', '..'], [[131, 131], [106, 106], [56, 56], [31, 31]])
    zone.update(floor=['gg', 'xx', 'xx', 'gg'], floor_kinds={'g': 'grass', 'x': 'stairs'})
    cuts = {part: (part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}
    got = make_zone.stair_pieces(zone, cuts)
    assert sorted((r['model'], r['at'], r['scale']) for r in got) == [
        ('left', [0.4, 0.32, 2.5], [1, 1, 1]), ('left', [0.4, 0.82, 1.5], [1, 1, 1]),
        ('right', [1.6, 0.32, 2.5], [1, 1, 1]), ('right', [1.6, 0.82, 1.5], [1, 1, 1])]


def test_past_a_shut_edge_the_face_s_last_height_is_carried_on(monkeypatch):
    zone = dict(ground(['.....', '#####', '#####'], [[31] * 5] * 3), zone='z', border=['r'] * 4)
    seen = []
    monkeypatch.setattr(make_zone, 'dressed', lambda ring, dress: seen.append(ring) or [])
    make_zone.bordered(zone, 'tile', None, dict(floor={}, wall='wall'))
    reach = make_zone.skirt.BORDER_REACH
    column = [seen[0]['heights'][reach + z][reach + 2] for z in range(3, 9)]      # south of the middle column, outwards
    assert column == [31] * 6, column      # a kerb a half course high: the ring's own block stands a cell over the walk
