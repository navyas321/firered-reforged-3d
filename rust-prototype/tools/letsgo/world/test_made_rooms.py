"""An added room's walls made by rule (design-added-places M6): flat faces on the north, west and east, a sill under the camera's line on the
south (nothing fades: D-1550), and a lift in the look of the room its door leads to."""
import json
import math
import random

import pytest

import make_zone
from world import made_gates, made_rooms

def _glb_json(data):
    return data[20:20 + int.from_bytes(data[12:16], 'little')].decode()


#  a room two cells deep: walls round its floor
ROOM = ['#####', '#...#', '#...#', '#####']


def test_the_south_row_is_a_sill_under_the_cameras_line():
    pitch = 26.0
    quads = made_rooms.walls(ROOM, 2.0, pitch)
    by_cell = {}
    for cell, _, corners, _ in quads:
        by_cell.setdefault(cell, []).extend(p for p, _ in corners)
    feet = 2.5      # the middle of the floor's southmost row
    for x in (1, 2, 3):
        for px, y, z in by_cell[(x, 3)]:
            assert y <= (z - feet) * math.tan(math.radians(pitch)) + 1e-9, 'a player on the floor north of it is seen'
        assert max(y for _, y, _ in by_cell[(x, 3)]) > 0.1, 'a blocked cell still shows something'
    for cell in ((2, 0), (0, 1), (4, 2)):
        assert max(y for _, y, _ in by_cell[cell]) == 2.0, 'north, west and east stand whole'
    assert (0, 0) not in by_cell, 'a corner that touches no floor shows no face'


def test_one_who_stands_in_a_wall_cell_is_seen_over_the_wall_south_of_him():
    """Lorelei's house: two dolls on the shelf along the north wall, the room's floor two cells south of them."""
    pitch, shelf = 26.0, ['############', '############', '............', '............']
    shown = {(9, 0), (10, 0)}
    for quads, most in ((made_rooms.walls(shelf, 3.0, pitch), 3.0), (made_rooms.walls(shelf, 3.0, pitch, shown=shown), made_rooms.PARTITION)):
        for x, z in shown:
            assert max(p[1] for cell, _, corners, _ in quads if cell == (x, z + 1) for p, _ in corners) == most


def test_a_lift_wears_the_room_its_door_leads_to():
    zones = {'x_elevator': {'doors': [{'to': 'x_1f'}]}, 'x_1f': {'doors': [{'to': 'x_elevator'}, {'to': 't_shop'}]},
             't_shop': {'source': {'room': 't_shop'}, 'doors': []}, 'y_elevator': {'doors': [{'to': 'y_hall'}]}, 'y_hall': {'source': {'room': 'hall'}, 'doors': []}}
    # changed 12-23: a source names no wall material, so make_zone could not wear it; donor() gives room_wear()'s row, the same rooms
    assert made_rooms.donor('y_elevator', zones) == {'from': 'y_hall', 'material': 'wall'}
    assert made_rooms.donor('x_elevator', zones) == {'from': 't_shop', 'material': 'wall'}, 'through an added floor to the building Let\'s Go has'
    assert made_rooms.donor('x_elevator', {'x_elevator': {'doors': []}}) is None


def test_the_walls_are_one_model_in_the_donors_material():
    source = ({'textures': ['t'], 'materials': [{'name': 'floor'}, {'name': 'wall'}]}, ['floor settings', 'wall settings'])
    model, settings = made_rooms.model_of(made_rooms.walls(ROOM, 2.0, 26.0), 1, source)
    assert model['materials'] == [{'name': 'wall'}] and settings == ['wall settings']
    mesh = model['meshes'][0]
    assert max(mesh['polys'][0]['faces']) == len(mesh['data']) // 32 - 1


def test_the_makers_own_wear_takes_the_donors_row(tmp_path, monkeypatch):
    """What make_zone does with it: room_wear() on donor()'s row, the donor's model read as gf2glb reads one."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 't_shop.json').write_text(json.dumps({'source': {'room': 't_shop'}}))
    model = made_rooms.model_of(made_rooms.walls(ROOM, 2.0, 26.0), 1, ({'textures': [], 'materials': [{'name': 'floor'}, {'name': 'wall01_t'}]}, [{}, {}]))
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model[0], model[1], str(tmp_path)))
    zones = {'x_elevator': {'doors': [{'to': 't_shop'}]}, 't_shop': {'source': {'room': 't_shop'}, 'doors': []}}
    worn = make_zone.room_wear('', str(tmp_path), str(tmp_path), made_rooms.donor('x_elevator', zones))
    assert worn is not None and worn[0][0]['materials'][worn[1]]['name'] == 'wall01_t'


def test_a_wall_wears_the_first_named_material_not_the_one_with_more_faces(tmp_path, monkeypatch):
    """A room's row names its wallpaper and its trim: the trim had one face more and every such room's walls wore it (black behind the clerks)."""
    (tmp_path / 'zones').mkdir()
    (tmp_path / 'zones' / 't_shop.json').write_text(json.dumps({'source': {'room': 't_shop'}}))
    two = {'textures': [], 'materials': [{'name': 'wall01_t'}, {'name': 'frame01_t'}]}
    paper = made_rooms.model_of(made_rooms.walls(ROOM, 2.0, 26.0)[:1], 0, (two, [{}, {}]))[0]
    trim = made_rooms.model_of(made_rooms.walls(ROOM, 2.0, 26.0), 1, (two, [{}, {}]))[0]
    model = dict(paper, materials=two['materials'], meshes=[paper['meshes'][0], dict(trim['meshes'][0], polys=[dict(trim['meshes'][0]['polys'][0], material=1)])],
                 groups=[dict(bone=0, mesh=0), dict(bone=0, mesh=1)])
    model['meshes'][0] = dict(paper['meshes'][0], polys=[dict(paper['meshes'][0]['polys'][0], material=0)])
    monkeypatch.setattr(make_zone, 'read_source', lambda romfs, source, work: (model, [{}, {}], str(tmp_path)))
    worn = make_zone.room_wear('', str(tmp_path), str(tmp_path), {'from': 't_shop', 'material': ['wall01_t', 'frame01_t']})
    assert worn[0][0]['materials'][worn[1]]['name'] == 'wall01_t'
    worn = make_zone.room_wear('', str(tmp_path), str(tmp_path), {'from': 't_shop', 'material': ['no_such', 'frame01_t']})
    assert worn[0][0]['materials'][worn[1]]['name'] == 'frame01_t'


def test_every_face_is_wound_to_be_seen_from_where_it_looks():
    """A room's north side stood black: the standing faces were wound backwards, so the game (which shows one side) drew none of them."""
    for quad in made_rooms.walls(['#####', '#...#', '#...#', '##.##'], 2.6, 45.0):
        _, _, corners, normal = quad
        a, b, c = (corners[i][0] for i in range(3))
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        cross = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        assert sum(cross[i] * normal[i] for i in range(3)) > 0, quad


def test_a_room_s_wall_tops_meet_black_and_black_lies_under_the_floor_to_the_south():
    """D-1665: Let's Go closes a room with a black lid at the walls' top, out past the room, and lays the same black under the floor south."""
    quads = made_rooms.lid(['###', '#.#', '#.#'], 3.0, 4, 2)
    assert all(kind == 'lid' and len({p[1] for p, _ in c}) == 1 and n == (0, 1, 0) for _, kind, c, n in quads)
    over = {cell for cell, _, c, _ in quads if c[0][0][1] == 3.0}
    assert {(0, 0), (1, 0), (2, 0), (0, 2), (2, 2), (-4, 0), (6, 2), (1, -4)} <= over and (1, 1) not in over and (1, -5) not in over and (-5, 0) not in over
    assert {cell[1] for cell, _, c, _ in quads if c[0][0][1] == -0.3} == {3, 4}
    assert all(c[0][0][1] in (3.0, -0.3) for _, _, c, _ in quads)


def test_a_wall_two_rows_thick_between_two_passages_does_not_hide_the_one_behind_it():
    """Route 16's gate house: the upper passage was all wall and black, the far row of a two-row wall and the lid over both at full height."""
    cells = ['#####', '#...#', '#####', '#####', '#...#', '#####']
    height, pitch = 3.0, 41.0
    for cell, kind, corners, normal in made_rooms.walls(cells, height, pitch) + made_rooms.lid(cells, height, 1, 1, pitch):
        x, z = cell
        if 1 <= x <= 3 and z in (2, 3):
            assert max(p[1] for p, _ in corners) <= made_rooms.PARTITION, (cell, kind)
    tall = [max(p[1] for p, _ in c) for cell, kind, c, _ in made_rooms.walls(cells, height, pitch) if cell == (2, 0)]
    assert tall == [height], 'the wall behind a passage stays whole'


def test_a_floor_that_reaches_the_grid_s_edge_has_its_wall_there():
    """Celadon's Prize Room: its floor spans the whole grid below the counter row, no cell is left there for a wall, and the room had
    black sides. The south stays open."""
    quads = made_rooms.walls(['#.#', '...', '...'], 2.0, 26.0)

    def along(axis, at, way):
        return {cell for cell, _, corners, looks in quads if looks == way and all(point[axis] == at for point, _ in corners)}

    assert along(0, 0, (1, 0, 0)) == {(-1, 1), (-1, 2)}
    assert along(0, 3, (-1, 0, 0)) == {(3, 1), (3, 2)}
    assert not along(2, 3, (0, 0, -1)), 'no wall across the south edge'


def test_a_harbour_hall_s_water_at_the_grid_s_edge_gets_no_wall():
    quads = made_rooms.walls(['#.#', '..~', '...'], 2.0, 26.0)
    east = {cell for cell, _, corners, looks in quads if looks == (-1, 0, 0) and all(point[0] == 3 for point, _ in corners)}
    assert east == {(3, 2)}


def test_a_wall_run_inside_a_room_has_its_own_top_as_let_s_go_s_do_and_no_black_lid():
    """The Rocket Warehouse (BUG-c8e276e1): a shelving run across the room lay under the black lid and read as a strip missing. A run that
    hangs from the north wall is that wall, whole."""
    cells = ['#########', '#...#...#', '#...##..#', '#...##..#', '#.......#', '#########']      # a run one wide, then two
    inner, hung = {(5, 2), (5, 3)}, {(4, 1), (4, 2), (4, 3)}
    covered = {cell for cell, _, _, _ in made_rooms.lid(cells, 3.0, 2, 2, 41.0)}
    assert not inner & covered
    assert hung | {(0, 2), (8, 2), (4, 0)} <= covered, 'the room is still closed all round'
    quads = made_rooms.walls(cells, 3.0, 41.0)
    for cell in inner:
        tops = [c for at, _, c, n in quads if at == cell and n == (0, 1, 0)]
        assert len(tops) == 1, cell
        assert max(p[1] for p, _ in tops[0]) == made_rooms.PARTITION
    assert max(p[1] for at, _, c, _ in quads if at == (2, 0) for p, _ in c) == 3.0, 'the far wall stays whole'


def test_no_block_higher_than_a_counter_stands_inside_a_room_and_none_under_a_thing():
    """Trainer Tower's lobby (BUG-147b0868): white blocks as high as the player all round him, half over the computer."""
    cells = ['###########', '#.........#', '#..#####..#', '#..#####..#', '#..#####..#', '#.........#', '###########']
    inner = {(x, z) for x in range(3, 8) for z in (2, 3, 4)}
    stood = {(3, 2), (4, 2)}
    quads = made_rooms.walls(cells, 3.0, 41.0, stood=stood)
    assert not [1 for at, _, _, _ in quads if at in stood]
    assert max(p[1] for at, _, c, _ in quads if at in inner for p, _ in c) <= made_rooms.PARTITION <= 0.8
    assert max(p[1] for at, _, c, _ in quads if at == (3, 0) for p, _ in c) == 3.0, 'the far wall stays whole'
    assert not (inner & {cell for cell, _, _, _ in made_rooms.lid(cells, 3.0, 2, 2, 41.0, stood=stood)})


def test_the_black_lid_lies_over_no_counter_that_stands_against_the_north_wall():
    """Trainer Tower's lobby (BUG-5e1a7b85): the counter's arm that runs up to the wall with the white partition on it had no floor north
    of it, so the lid lay over it at the walls' height, a black slab above the arm. A counter has its own top."""
    cells = ['#####', '#.#.#', '#.#.#', '#####', '#...#']
    counters = {(2, 1), (2, 2), (2, 3), (1, 3), (3, 3)}
    arm = {(2, 1), (2, 2)}
    covered = {cell for cell, _, _, _ in made_rooms.lid(cells, 3.0, 2, 2, 41.0, counters=counters)}
    assert not arm & covered
    assert {(0, 1), (4, 2), (2, 0)} <= covered, 'the room is still closed all round'
    tops = [at for at, _, _, n in made_rooms.walls(cells, 3.0, 41.0, counters=counters) if at in arm and n == (0, 1, 0)]
    assert sorted(tops) == sorted(arm), 'the arm keeps its own top'


#  rooms copied from the made cells
PRIZE = ['#########', '#########', '#.......#', '#########']      # Celadon's Prize Room, rows 0 to 3
PRIZE_STOOD = {(1, 1), (2, 1), (6, 1), (7, 1), (0, 2), (8, 2)} | {(x, 3) for x in range(9)}
PRIZE_COUNTERS = {(0, 1), (0, 2), (8, 1), (8, 2)} | {(x, 3) for x in range(1, 8)}
GATE = ['#...........#', '#############', '#############', '#...........#', '#############', '#...........#']      # Route 16's gate, rows 5 to 10
GATE_COUNTERS = {(x, 4) for x in range(2, 11)}
GATE_END = ['#...........#', '########..###', '#......#..###', '#......#..###']      # the same, rows 14 to 17
GATE_END_COUNTERS = {(x, 1) for x in range(2, 8)} | {(7, 2), (7, 3)}
LOBBY = ['###################', '###################', '#######...#########', '#######...#########', '#######.....#######',
         '#########.#########', '#######.#.#.#######', '#######.#.#.#######', '#########.#######.#', '####..###.##...#...',
         '#########..########']      # Trainer Tower's lobby, rows 0 to 10
LOBBY_COUNTERS = {(1, 8), (1, 9), (1, 10), (2, 10), (3, 10), (4, 10), (5, 10), (6, 10), (7, 5), (7, 9), (7, 10), (8, 5), (8, 6), (8, 7), (8, 8),
                  (10, 5), (10, 6), (10, 7), (10, 8), (10, 9), (11, 5), (11, 9), (11, 10), (12, 10), (13, 10), (14, 10), (16, 10), (18, 10)}


def faces_of(quads, cell, looks):
    return [(min(p[1] for p, _ in c), max(p[1] for p, _ in c)) for at, _, c, n in quads if at == cell and n == looks]


def test_a_back_wall_cell_between_two_shelves_is_full_wall():
    field = made_rooms.field(PRIZE, PRIZE_COUNTERS, 3.0, 26.0, PRIZE_STOOD)
    quads = made_rooms.walls(PRIZE, 3.0, 26.0, stood=PRIZE_STOOD, counters=PRIZE_COUNTERS)
    for x in (3, 4, 5):
        assert field[x, 1] == ('wall', 3.0)
        assert faces_of(quads, (x, 1), (0, 0, 1)) == [(0.0, 3.0)]
    assert faces_of(quads, (3, 1), (-1, 0, 0)) == [(0.0, 3.0)] == faces_of(quads, (5, 1), (1, 0, 0))


def test_a_wall_across_a_room_is_one_low_block():
    field = made_rooms.field(GATE, GATE_COUNTERS, 3.0, 26.0)
    assert {field[x, z] for x in range(1, 12) for z in (1, 2)} == {('partition', made_rooms.PARTITION)}
    quads = made_rooms.walls(GATE, 3.0, 26.0, counters=GATE_COUNTERS)
    assert not any(faces_of(quads, (x, 1), (0, 0, 1)) or faces_of(quads, (x, 2), (0, 0, -1)) for x in range(1, 12))


def test_a_counter_cell_is_a_counter():
    field = made_rooms.field(GATE, GATE_COUNTERS, 3.0, 26.0)
    assert {field[x, 4] for x in range(1, 12)} == {('counter', made_rooms.COUNTER)}, 'the two ends by touching'
    quads = made_rooms.walls(GATE, 3.0, 26.0, counters=GATE_COUNTERS)
    assert {kind for at, kind, _, _ in quads if at[1] == 4 and 1 <= at[0] <= 11} == {'counter'}


def test_the_side_wall_faces_a_low_block():
    quads = made_rooms.walls(GATE, 3.0, 26.0, counters=GATE_COUNTERS)
    for z in (1, 2, 4):
        assert faces_of(quads, (0, z), (1, 0, 0)) == [(0.74, 3.0)] == faces_of(quads, (12, z), (-1, 0, 0))


def test_a_counter_s_corner_is_one_height():
    field = made_rooms.field(GATE_END, GATE_END_COUNTERS, 3.0, 26.0)
    assert {field[c] for c in [(x, 1) for x in range(1, 8)] + [(7, 2), (7, 3)]} == {('counter', 0.74)}
    assert {field[x, z] for x in (10, 11) for z in (1, 2, 3)} == {('sill', 0.24)}


def test_the_lobby_s_way_north_runs_between_counters():
    field = made_rooms.field(LOBBY, LOBBY_COUNTERS, 3.0, 26.0)
    way = [(7, 5), (8, 5), (10, 5), (11, 5), (8, 6), (10, 6), (8, 7), (10, 7), (8, 8), (8, 9), (11, 8), (11, 9), (11, 10), (7, 10)]
    assert {field[c] for c in way} == {('counter', 0.74)}, [c for c in way if field[c][0] != 'counter']


def test_the_lobby_s_back_wall_is_whole():
    field = made_rooms.field(LOBBY, LOBBY_COUNTERS, 3.0, 26.0)
    assert {field[x, 8] for x in (4, 5, 6, 12, 13, 14, 15, 16)} == {('wall', 3.0)}


def test_a_low_block_s_top_is_not_the_wallpaper():
    field = made_rooms.field(GATE, GATE_COUNTERS, 3.0, 26.0)
    wears = {'partition': {'cap'}, 'sill': {'cap', 'black'}, 'counter': {'counter'}}
    for cell, kind, corners, normal in made_rooms.walls(GATE, 3.0, 26.0, counters=GATE_COUNTERS):
        if normal == (0, 1, 0):
            assert kind in wears[field[cell][0]], (cell, kind)


def test_no_strip_between_two_heights_is_bare():
    chance = random.Random(1225)
    for _ in range(3000):
        wide, deep = chance.randrange(6, 21), chance.randrange(6, 21)
        cells = [''.join(chance.choice('##...~') for _ in range(wide)) for _ in range(deep)]
        counters = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '#' and chance.random() < 0.15}
        field = made_rooms.field(cells, counters, 3.0, 41.0)
        water = {(x, z) for z, row in enumerate(cells) for x, c in enumerate(row) if c == '~'}
        assert not made_rooms.gaps(field, made_rooms.walls(cells, 3.0, 41.0, counters=counters), water), cells


def test_a_thick_south_wall_is_flat():
    """Trainer Tower's roof, rows 8 to 15."""
    roof = ['##..............##', '###............###'] + ['#' * 18] * 6
    field = made_rooms.field(roof, (), 3.0, 41.0)
    sills = {c: h for c, (kind, h) in field.items() if kind == 'sill'}
    assert len(sills) == 86 and all(len({h for (x, _), h in sills.items() if x == column}) == 1 for column, _ in sills)


def test_a_counter_that_ends_at_the_room_s_south_edge_is_closed_there():
    """Route 16's gate: the counter's arm runs to the south edge, and the camera looked into its open end: a black wedge."""
    room = ['#...#', '#.#.#', '#.#.#']
    quads = made_rooms.walls(room, 2.0, 26.0, counters={(2, 1), (2, 2)})
    end = [corners for cell, kind, corners, way in quads if cell == (2, 2) and way == (0, 0, 1)]
    assert len(end) == 1 and {y for (_, y, _), _ in end[0]} == {0.0, made_rooms.COUNTER}


def test_a_counter_s_top_wears_one_plain_patch_of_its_picture():
    cells = ['#####', '#...#', '#.#.#', '#...#']
    tops = [q for q in made_rooms.walls(cells, 2.0, 26.0, 0.4, counters=[(2, 2)], patch=(0.1, 0.5, 0.25)) if q[1] == 'counter' and q[3] == (0, 1, 0)]
    assert tops
    for _, _, corners, _ in tops:
        assert {(round(u, 3), round(v, 3)) for _, (u, v) in corners} == {(0.1, 0.5), (0.35, 0.5), (0.35, 0.75), (0.1, 0.75)}
    plain = [q for q in made_rooms.walls(cells, 2.0, 26.0, 0.4, counters=[(2, 2)]) if q[1] == 'counter' and q[3] == (0, 1, 0)]
    assert any(max(u for _, (u, _) in c) > 1 for _, _, c, _ in plain)      # with no patch said, laid as before


# Trainer Tower and the rest houses, one design (12-26): tests of it, the pure maker's part.
def test_only_counter_cells_are_counter():
    cells = ['#####', '#.#.#', '#.##.', '#...#']
    got = made_rooms.field(cells, {(2, 2)}, 2.6, 26.0, beside=False)      # the rooms whose counter cells are read from their tiles
    assert [c for c, (kind, _) in got.items() if kind == 'counter'] == [(2, 2)], 'a shut cell beside a counter is no counter'


def test_a_low_top_wears_one_plain_patch():
    u, v, side = patch = (0.1, 0.2, 0.3)
    cells = ['#####', '#.#.#', '#.###', '#...#']
    for _, _, corners, look in made_rooms.walls(cells, 2.6, 26.0, repeat=0.5, patch=patch):
        if look == (0, 1, 0) and corners[0][0][1] < 2.6:
            assert all(u - 1e-9 <= a <= u + side + 1e-9 and v - 1e-9 <= b <= v + side + 1e-9 for _, (a, b) in corners), 'never the whole picture repeated'


def test_a_roof_is_open():
    cells = ['#####', '#...#', '#.#.#', '#...#']
    quads = made_rooms.walls(cells, 2.6, 26.0, sky=True)
    assert max(p[1] for _, _, corners, _ in quads for p, _ in corners) <= made_rooms.PARTITION, 'no wall ring over the parapet'


def test_a_counter_that_ends_at_the_south_wall_closes_its_end():
    """The Safari rest house: from (6, 9) one looked into the counter's open end, black (BUG-5e1a7b85)."""
    cells = ['#####', '#.#.#', '#.#.#', '#####']
    quads = made_rooms.walls(cells, 2.6, 26.0, counters={(2, 1), (2, 2)})
    ends = [corners for at, kind, corners, way in quads if at == (2, 2) and way == (0, 0, 1)]
    assert ends and min(p[1] for p, _ in ends[0]) == 0.0


def test_the_south_wall_under_a_counter_s_end_is_the_sill_its_neighbours_are():
    """The Safari's rest houses: the counter runs to the south wall, whose cell there stood a full wall with no face to the south, a black gap (BUG-5e1a7b85)."""
    cells = ['########', '#......#', '#....#.#', '#....#.#', '########']
    field = made_rooms.field(cells, {(5, 2), (5, 3)}, 3.0, 41.0, beside=False)
    assert field[(5, 4)] == field[(4, 4)] and field[(5, 4)][1] < 1.0, field[(5, 4)]


def test_a_walls_picture_runs_on_from_cell_to_cell():
    """RESORT GORGEOUS HOUSE (BUG-5e1a7c18): the donor's picture goes over five cells, and each cell's face began it again: its
    joints stood doubled at every seam."""
    quads = made_rooms.walls(ROOM, 2.0, 26.0, 0.2)
    for way, along in (((0, 0, 1), lambda p: p[0]), ((1, 0, 0), lambda p: -p[2])):
        faces = sorted((c for _, kind, c, n in quads if kind == 'wall' and tuple(n) == way), key=lambda c: along(c[0][0]))
        assert len(faces) >= 2, way
        for a, b in zip(faces, faces[1:]):
            if abs(along(a[1][0]) - along(b[0][0])) < 1e-6:
                assert abs(a[1][1][0] - b[0][1][0]) < 1e-9, way
        assert all(abs(c[1][1][0] - c[0][1][0] - 0.2) < 1e-9 for c in faces), way


def test_the_gorgeous_houses_tall_gold_pieces_are_as_high_as_fire_reds():
    """FireRed's two tall yellow pieces at (0,0-1) and (10,0-1) take the whole wall; a red half curtain stood there."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    rows = next(t['resort_gorgeous_house'] for t in table.values() if isinstance(t, dict) and isinstance(t.get('resort_gorgeous_house'), list))
    for cells in ([0, 1, 1, 0], [10, 1, 1, 0]):
        assert [r['rule'] for r in rows if r['cells'] == cells] == ['gilt_panel']
    parts = made_gates.parts('gilt_panel', 1)
    assert max(box[3] for _, box in parts) >= 2.8 and {m for m, _ in parts} <= set(made_gates.OWN)
    assert max(box[1] for _, box in parts) - min(box[0] for _, box in parts) >= 0.9


def test_the_museum_walls_skirting_ends_the_joints_at_its_upper_edge():
    """RESORT GORGEOUS HOUSE (BUG-5e1a7c18): Let's Go's room cuts the picture in two bands, the skirting's boards up to 0.31 of a cell
    (to the picture's white line at 0.068) and the plaster above it from 0.289 (the cornice at the top of a wall three cells high);
    ours ran the picture from the floor up, and the boards' joints stood on the plaster."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        bands = json.load(f)['kinds']['room_museum']['wall_bands']
    quads = made_rooms.walls(ROOM, 3.0, 26.0, 0.2, bands=bands)
    faces = [c for _, kind, c, n in quads if kind == 'wall' and tuple(n) == (0, 0, 1)]
    assert faces
    tops = set()
    for corners in faces:
        low, high = sorted({p[1] for p, _ in corners})
        v = {p[1]: uv[1] for p, uv in corners}
        assert not low < 0.31 - 1e-9 < high - 2e-9, (low, high)      # no face spans the skirting's edge
        if high <= 0.31 + 1e-9:
            assert abs(v[low] - (0.006 + low * 0.2)) < 1e-9 and v[high] < 0.069
        else:
            assert v[low] > 0.28, 'the joints (up to 0.111 of the picture) show on the plaster'
            assert abs(v[high] - (0.227 + high * 0.2)) < 1e-9
        tops.add(round(high, 2))
    assert {0.31, 3.0} <= tops
    assert made_rooms.walls(ROOM, 3.0, 26.0, 0.2) == made_rooms.walls(ROOM, 3.0, 26.0, 0.2, bands=())


def test_the_gorgeous_houses_gold_pieces_are_yellow_and_take_no_shadow():
    """The head juts further than all under it and the sun's shadow falls straight down: the body showed green (BUG-5e1a7c18). Let's
    Go's own wall things take no shadow."""
    _, settings, _ = made_gates.own('gilt_panel', 1)
    assert settings and all(s['switches'].get('ReceiveShadow') is False for s in settings)
    for name in {m for m, _ in made_gates.parts('gilt_panel', 1)}:
        r, g, b, _ = made_gates.OWN[name]
        assert r >= g and b < 0.8 * g, (name, made_gates.OWN[name])


def test_an_added_room_s_south_row_stands_as_its_side_walls_do(tmp_path):
    """BUG-5e1a7c5d: a room was a box open to the south; turned round he saw the void. Its south wall stands south of the last floor row in the
    room's own wall, its doorway open to door height and dark behind, black at wall height far south; the sill and the black under it stay."""
    from test_make_zone import folder, part, mesh      # the made-up donor of the maker's own tests
    model = dict(textures=['brick'], materials=[dict(name='wall01_t', shader='FieldObjectShader', maps=[('Texture01', 0)], switches={}, values={}, colors={})],
                 groups=[dict(bone=0, mesh=0)], bones=[part()], meshes=[mesh(((0, 0), (100, 0), (0, 100)))])
    settings = [dict(name='wall01_t', shader='FieldObjectShader', switches={}, values={}, colors={}, render={}, maps=[dict(slot='Texture01', picture='brick', sampler={})])]
    donor = (dict(textures=model['textures'], materials=model['materials']), settings, make_zone.Pictures(str(tmp_path), folder(tmp_path / 'tex', brick=(90, 60, 40, 255))))
    cells = ['#####', '#...#', '#...#']
    zone = dict(zone='made_house', kind='room', cells=cells, doors=[dict(id='d', cells=[[2, 2]], dir='south')])
    pieces, files, _ = make_zone.room_walls(str(tmp_path), zone, dict(room_wall=(donor, 0, 1.0), edges=dict(r=dict(tall=2.0))), cells)
    faces = []
    for p in pieces:
        for material, three in make_zone.made_triangles((tmp_path / p['model']).read_bytes(), fourth=True):
            faces.append((material, three, p))
    with_wall = [(m, t, p) for m, t, p in faces if p.get('fourth_wall')]
    assert with_wall and {p['model'] for p in pieces} <= files
    names = set()
    for p in pieces:
        if p.get('fourth_wall'):
            names |= {m['name'] for m in json.loads(_glb_json((tmp_path / p['model']).read_bytes()))['materials']}
    assert names == {'wall01_t_fourthwall', 'bm_combg_made_fourthwall'}
    pts = [c for _, t, _ in with_wall for c in t]
    south = [t for _, t, _ in with_wall if all(abs(c[2] - 3.0) < 1e-6 for c in t)]
    assert south and max(c[1] for t in south for c in t) == 2.0 and {round(c[0]) for t in south for c in t} >= {1, 4}, 'whole height over the width'
    for t in south:
        if min(c[0] for c in t) >= 2 - 1e-6 and max(c[0] for c in t) <= 3 + 1e-6:
            assert min(c[1] for c in t) >= 1.48 - 1e-6, 'the doorway is open to door height'
    assert max(c[2] for c in pts) == pytest.approx(3 + 22) and {round(c[1], 3) for c in pts if c[2] > 4.5} == {2.0}, 'black at wall height far south'
    assert any(abs(c[2] - 4.0) < 1e-6 and c[1] <= 1.48 + 1e-6 for c in pts), 'the dark behind the doorway, a cell deep'
    lid = [c for _, t, p in faces if not p.get('fourth_wall') for c in t]
    assert -0.3 in {round(c[1], 3) for c in lid}, 'the black under the floor is as it was'
    assert make_zone.solid_of(str(tmp_path), zone, None, pieces) == make_zone.solid_of(str(tmp_path), zone, None, [p for p in pieces if not p.get('fourth_wall')])


def test_no_fourth_wall_for_a_roof_or_a_room_whose_south_is_water():
    assert made_rooms.fourth(['#...#', '#~~~#'], 2.0) == {}
    assert made_rooms.fourth(['#...#', '#...#'], 2.0, sky=True) == {}


def test_a_room_of_two_depths_has_two_straight_walls_and_the_short_one_between():
    quads = made_rooms.fourth(['......', '......', '...###', '...###', '...###'], 2.0)['wall']
    south = {(cell, corners[0][0][2]) for cell, _, corners, normal in quads if tuple(normal) == (0, 0, -1)}
    assert {z for cell, z in south if cell[0] < 3} == {5} and {z for cell, z in south if cell[0] >= 3} == {2}
    between = [c for _, _, c, n in quads if n[0]]
    assert between and all(p[0] == 3 and 2 <= p[2] <= 5 for c in between for p, _ in c)


def test_the_center_s_made_wall_wears_the_orange_half_of_let_s_go_s_sheet():
    """BUG-5e1a7ca3: Let's Go's own walls read v 0.5 (foot) to 1 (top); the lower half of the sheet holds red panels and a grey block
    (ONE ISLAND's Center). `repeat`: the sheet's, as the made piece showed it."""
    with open(make_zone.DRESS, encoding='utf-8') as f:
        table = json.load(f)
    row = table['kinds']['room_center']
    quads = made_rooms.walls(['###', '#.#', '###'], row['rock']['tall'], table['room_pitch'], 1 / 6, bands=row.get('wall_bands') or ())
    v = [uv[1] for _, kind, corners, _ in quads if kind == 'wall' for _, uv in corners]
    assert v and 0.5 - 1e-6 <= min(v) and max(v) <= 1.0 + 1e-6, (min(v), max(v))
