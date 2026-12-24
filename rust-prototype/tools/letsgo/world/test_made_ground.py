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
            found = at(faces, (i + 0.5) / 2, (j + 0.5) / 2)
            assert len(found) == 1, (i, j, found)      # one face over every part of every cell: no hole, nothing twice
            high[i, j] = found[0][1]
    assert at(faces, 0.25, 0.25) == [('lid', 2.81)] and at(faces, 3.25, 0.25) == [('grass', 0.81)]      # rock is a mass; a tree stands on ground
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
            if b is not None and abs(a - b) > 1e-9:
                asked += 1
                assert (key, round(min(a, b), 3), round(max(a, b), 3)) in closed, (i, j, n, a, b)
    assert asked > 10


def test_a_wall_faces_the_lower_side_and_the_ground_faces_up():
    def normal(q):
        u, v = [q[1][i] - q[0][i] for i in range(3)], [q[2][i] - q[0][i] for i in range(3)]
        return u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]
    faces = made_ground.faces(ZONE, TOPS)
    assert all(normal(q)[1] > 0 for quads in faces.values() for q in quads if len({p[1] for p in q}) == 1)
    for role, q in walls(faces):
        n = normal(q)
        x, y, z = (sum(p[i] for p in q) / 4 for i in range(3))
        out = [0.1 * (1 if c > 1e-9 else -1 if c < -1e-9 else 0) for c in n]
        before = at(faces, x + out[0], z + out[2])
        assert not before or before[0][1] <= min(p[1] for p in q) + 1e-9, (role, q)


def test_a_ladder_cell_has_an_opening_and_a_ladder_and_thin_ice_its_states(tmp_path):
    import make_zone
    zone = dict(zone='z', cells=['...'], heights=[[0, 50, 0]], floor=['lon'], floor_kinds={'l': 'ladder', 'o': 'pit', 'n': 'thin_ice'})
    pieces = make_zone.Pieces('romfs', str(tmp_path), str(tmp_path))
    placed_, shown, files = make_zone.cell_things(zone, pieces)
    assert [p['at'] for p in placed_] == [[0.5, 0.0, 0.5], [1.5, 0.5, 0.5]] and placed_[0]['model'] != placed_[1]['model']
    assert [r['shown_when'] for r in shown] == [[dict(cell=[2, 0], ice=state)] for state in ('cracked', 'broken')]
    assert len({r['model'] for r in shown}) == 2 and {p['model'] for p in placed_ + shown} <= files
    corners = [c for _, three in make_zone.made_triangles((tmp_path / placed_[0]['model']).read_bytes()) for c in three]
    assert max(c[1] for c in corners) >= 0.7 and max(c[2] for c in corners) <= 0.0 + 1e-6      # the ladder stands, on the cell's north part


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
    tops = {(int(min(p[0] for p in q)), int(min(p[2] for p in q))): max(p[1] for p in q) for q in seen[0]['lid']}
    assert (1, 1) not in tops and tops[0, 0] == 1.0 and zone['cells'][1] == '###'


def test_a_shut_cell_on_the_water_s_edge_raises_no_block_above_its_bank():
    """One Island's pier: a shut rock cell whose bank already stands a step above the water was raised a cell more, a tall plain brown block
    beside the steps. Its bank is its face; a rock cell over land still rises, and so does one level with the water."""
    zone = dict(kind='town', cells=['###', '~.~'], walls=['rrr', '   '], heights=[[100, 100, 0], [0, 100, 0]])
    half = made_ground.surface(zone, {'r': 1.0})
    tops = [half[2 * x, 1] for x in range(3)]
    assert tops[0] == (1.0, 'grass'), tops                        # water south, a bank a cell high: no block
    assert tops[1] == (2.0, 'lid'), tops                          # land south: the rock rises
    assert tops[2] == (1.0, 'lid'), tops                          # level with the water: the rock is its only face


def test_cracked_thin_ice_is_one_flat_face_of_cracks_on_the_ice(tmp_path):
    """Whole thin ice is the sheet itself; once stepped on, lines that branch out to the cell's edges lie on it: no plate, no strip, no bar."""
    import made_ice
    import make_zone
    zone = dict(zone='z', cells=['.'], heights=[[0]], floor=['n'], floor_kinds={'n': 'thin_ice'})
    _, shown, _ = make_zone.cell_things(zone, make_zone.Pieces('romfs', str(tmp_path), str(tmp_path)))
    cracked = [three for _, three in make_zone.made_triangles((tmp_path / shown[0]['model']).read_bytes())]
    assert len(cracked) == 2 and len({c[1] for t in cracked for c in t}) == 1
    alpha = made_ice.cracks_picture().getchannel('A')
    size = alpha.width
    assert sum(1 for p in alpha.getdata() if p == 0) > size * size / 2
    near = size // 10
    edges = [alpha.crop(box).getbbox() for box in ((0, 0, near, size), (size - near, 0, size, size), (0, 0, size, near), (0, size - near, size, size))]
    assert sum(e is not None for e in edges) >= 3


ICE_ROWS = dict(kind='cave', cells=['....'] * 3, floor=['cccc', 'cnnc', 'cccc'], floor_kinds={'c': 'cave', 'n': 'thin_ice'}, heights=[[0] * 4] * 3)


def test_frost_follows_the_body_of_ice_not_each_cell():
    faces = made_ground.faces(ICE_ROWS, {'r': 1.0})
    assert len(faces['frost']) == 6
    assert not any(min(p[0] for p in q) < 2 < max(p[0] for p in q) for q in faces['frost'])      # none across the side the two share


def test_the_ice_s_picture_runs_on_from_cell_to_cell():
    faces = made_ground.faces(ICE_ROWS, {'r': 1.0})
    model = made_ground.model_of({'thin_ice': faces['thin_ice']}, {'thin_ice': (0, None, 0.25)}, dict(textures=[], materials=[]))
    values = struct.unpack('<%df' % (len(model['meshes'][0]['data']) // 4), model['meshes'][0]['data'])
    us = {round(values[i], 4) for i in range(6, len(values), 8)}
    assert us == {0.25, 0.5, 0.75}, us


def test_a_bank_has_water_on_any_side():
    zone = dict(kind='town', cells=['~#.'], walls=[' r '], heights=[[0, 131, 131]])
    assert made_ground.surface(zone, {'r': 1.0})[2, 0] == (1.31, 'grass')


def test_the_sides_are_the_walls_the_ground_draws():
    zone = dict(kind='town', cells=['...', '#.#', '~.~'], walls=['   ', 'r r', '   '], floor=['ggg', 'gxg', 'gkg'],
                floor_kinds={'g': 'grass', 'x': 'stairs', 'k': 'plank'}, heights=[[131] * 3, [131, 81, 131], [0, 31, 0]])
    listed = [(s['low'], s['high']) for s in made_ground.sides(zone, {'r': 1.0})]
    drawn = [(round(min(p[1] for p in q), 4), round(max(p[1] for p in q), 4)) for role, q in walls(made_ground.faces(zone, {'r': 1.0}))]
    assert sorted(listed) == sorted(drawn)


def test_a_flight_of_stairs_is_drawn_with_the_edge_of_each_step():
    """One Island's pier: two treads of one rock under flat light read as a plain tan box where FireRed draws a flight."""
    zone = dict(kind='town', cells=['...'] * 3, walls=['   '] * 3, floor=['ggg', 'gxg', 'ggg'], floor_kinds={'g': 'grass', 'x': 'stairs'},
                heights=[[131] * 3, [131, 81, 131], [31] * 3])
    noses = made_ground.faces(zone, {'r': 1.0})['nose']
    assert len(noses) == 4
    at = sorted((round(max(p[2] for p in q), 3), q[0][1]) for q in noses)
    assert [z for z, _ in at] == [1.25, 1.5, 1.75, 2.0]
    assert at[0][1] == at[1][1] > at[2][1] == at[3][1]      # on the two treads, the north one higher
    assert all(max(p[2] for p in q) - min(p[2] for p in q) < 0.08 for q in noses)
    assert 'nose' not in made_ground.faces(dict(zone, floor=['ggg'] * 3), {'r': 1.0})


def test_a_waterfall_is_drawn_as_water_on_its_top_and_down_its_drop():
    zone = dict(kind='route', cells=['~', '.', '~'], walls=[' '] * 3, floor=['g', 'a', 'g'], floor_kinds={'g': 'grass', 'a': 'waterfall'},
                heights=[[31], [31], [0]])
    faces = made_ground.faces(zone, {'r': 1.0})
    assert 'waterfall' in faces and 'ground' not in faces and 'grass' not in faces
    assert any(max(p[1] for p in q) - min(p[1] for p in q) > 0.3 for q in faces['waterfall']), 'the drop into the lower pool'
