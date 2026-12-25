"""An added room's walls made by rule (design-added-places M6): flat faces on the north, west and east, a sill under the camera's line on the
south (nothing fades: D-1550), and a lift in the look of the room its door leads to."""
import json
import math

import make_zone
from world import made_rooms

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
    for quads, seen in ((made_rooms.walls(shelf, 3.0, pitch), False), (made_rooms.walls(shelf, 3.0, pitch, shown=shown), True)):
        for x, z in shown:
            over = [(y, pz - (z + 0.5)) for cell, _, corners, _ in quads if cell[0] == x for (_, y, pz), _ in corners if pz > z + 0.5]
            assert all(y <= far * math.tan(math.radians(pitch)) + 1e-9 for y, far in over) == seen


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
    seen = lambda x, z: math.tan(math.radians(pitch)) * (z - (1 + 0.5))      # the camera's line to the feet on row 1, at row z's near edge
    for cell, kind, corners, normal in made_rooms.walls(cells, height, pitch) + made_rooms.lid(cells, height, 1, 1, pitch):
        x, z = cell
        if 1 <= x <= 3 and z in (2, 3):
            assert max(p[1] for p, _ in corners) <= seen(x, z) + 0.01, (cell, kind)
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
    """The Rocket Warehouse (BUG-c8e276e1): a shelving run across the room lay under the black lid and read as a strip missing."""
    cells = ['#########', '#...#...#', '#...##..#', '#...##..#', '#.......#', '#########']      # a run one wide, then two
    inner = {(4, 1), (4, 2), (5, 2), (4, 3), (5, 3)}
    covered = {cell for cell, _, _, _ in made_rooms.lid(cells, 3.0, 2, 2, 41.0)}
    assert not inner & covered
    assert {(0, 2), (8, 2), (4, 0)} <= covered, 'the room is still closed all round'
    quads = made_rooms.walls(cells, 3.0, 41.0)
    for cell in inner:
        tops = [c for at, _, c, n in quads if at == cell and n == (0, 1, 0)]
        assert len(tops) == 1, cell
        assert max(p[1] for p, _ in tops[0]) <= made_rooms.INNER
    assert max(p[1] for at, _, c, _ in quads if at == (2, 0) for p, _ in c) == 3.0, 'the far wall stays whole'


def test_no_block_higher_than_a_counter_stands_inside_a_room_and_none_under_a_thing():
    """Trainer Tower's lobby (BUG-147b0868): white blocks as high as the player all round him, half over the computer."""
    cells = ['###########', '#.........#', '#..#####..#', '#..#####..#', '#..#####..#', '#.........#', '###########']
    inner = {(x, z) for x in range(3, 8) for z in (2, 3, 4)}
    stood = {(3, 2), (4, 2)}
    quads = made_rooms.walls(cells, 3.0, 41.0, stood=stood)
    assert not [1 for at, _, _, _ in quads if at in stood]
    assert max(p[1] for at, _, c, _ in quads if at in inner for p, _ in c) <= made_rooms.INNER <= 0.8
    assert max(p[1] for at, _, c, _ in quads if at == (3, 0) for p, _ in c) == 3.0, 'the far wall stays whole'
    assert not (inner & {cell for cell, _, _, _ in made_rooms.lid(cells, 3.0, 2, 2, 41.0, stood=stood)})
