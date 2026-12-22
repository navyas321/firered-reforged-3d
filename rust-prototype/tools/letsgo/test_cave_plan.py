"""reports/design-cave-floors-1222.md: the plan of a cave's floor, on a made-up cave and over FireRed's own caves."""
import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import cave_plan          # noqa: E402
import game_data          # noqa: E402
import world_fit          # noqa: E402

PROTO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

# . floor  X rock  S stairs  L ledge (jumped south)  H ladder  F fall warp  I ice  W water  A arrow warp (walked out of southwards, into the wall)
ROWS = ['XXXXXXXXX',
        'X..H....X',
        'X.......X',
        'XXXSSXX.X',
        'X...F..LX',
        'X.I.A..WX',
        'XXXXXXXXX',
        'XXXXXXXXX']
BEHAVIOUR = {'S': 0x2A, 'L': 0x3B, 'H': 0x61, 'F': 0x66, 'I': 0x23, 'A': 0x65}
TILE = {'X': 'X', 'W': 'W', 'L': 'L'}


def made_up():
    w = len(ROWS[0])
    north = {(x, z) for z in (1, 2) for x in range(w)}
    return dict(id='made_up_cave', map_type='MAP_TYPE_UNDERGROUND', tiles=[''.join(TILE.get(c, '.') for c in r) for r in ROWS],
                behaviors=[BEHAVIOUR.get(c, 0) for r in ROWS for c in r], cells=[(4 if (x, z) in north else 3) << 12 for z in range(len(ROWS)) for x in range(w)],
                warps=[dict(at=[4, 5])], tilesets=['primary/general', 'secondary/cave'])


def test_a_made_up_cave_is_planned_by_firereds_cells():
    fm = made_up()
    wrong = lambda x, z: 0.3 * x if z >= 4 else -1.0       # a slope across the south level, the flight's head lower than its foot
    p = cave_plan.plan(fm, hint=wrong)
    kind, level, top = p['kind'], p['level'], p['top']
    assert [kind[c] for c in ((3, 1), (4, 4), (2, 5), (3, 3), (7, 4), (4, 6), (7, 5))] == ['shaft', 'pit', 'ice', 'ramp', 'ledge', 'way out', 'water']
    south, north = level[(1, 4)], level[(1, 1)]
    assert south != north and level[(3, 2)] == north == level[(3, 1)], 'the cells beside a flight belong to their level'
    assert {top[c] for c, n in level.items() if n == south and c in top} == {(p['height'][south],) * 2}, 'one height a level'
    assert p['height'][north] == p['height'][south] + 1.0, 'the flight climbs north though the model says down'
    assert top[(3, 3)] == top[(4, 3)] == (p['height'][north], p['height'][south]), 'a straight line from the south level to the north level'
    assert (3, 1) not in top and (4, 4) not in top and (0, 0) not in top, 'a shaft, a pit and rock have no top'
    assert top[(4, 6)] == (p['height'][south],) * 2, 'the way out lies at the level one leaves it from'
    assert (7, 4) in top


def test_a_level_nine_tenths_drawn_whole_keeps_the_models_floor_there():
    fm = made_up()
    p = cave_plan.plan(fm, own=lambda x, z, y: z < 4 or (x, z) == (1, 4))
    north, south = p['level'][(1, 1)], p['level'][(1, 4)]
    assert {c for c, n in p['level'].items() if n == north and c in p['top']} <= p['kept'], 'the level the model draws whole keeps its floor'
    assert not any(p['level'].get(c) == south for c in p['kept']), 'a level under the share is made whole'


def test_the_laid_floor_has_one_face_a_sample_and_every_step_is_closed(tmp_path):
    from PIL import Image
    fm = made_up()
    p = cave_plan.plan(fm, hint=lambda x, z: 0.3 * x if z >= 4 else -1.0)
    looks = {}
    for name in ('floor', 'cliff'):
        Image.new('RGB', (4, 4)).save(tmp_path / (name + '.png'))
        looks[name] = (str(tmp_path / (name + '.png')), 1.0)
    grid, water, path = cave_plan.lay(str(tmp_path), 'made_up_cave', fm, p, looks)
    tris = [(mat, tri) for _, mat, tri in world_fit.glb_triangles(path, materials=True)]
    up = lambda tri: max(v[1] for v in tri) - min(v[1] for v in tri) < 1e-4
    floors = {}
    for mat, tri in tris:
        if up(tri) and mat != 'sevii_top':
            floors.setdefault(mat, []).append(tri)

    def over(x, z):
        found = set()
        for group in floors.values():
            for (ax, ay, az), (bx, by, bz), (cx, cy, cz) in group:
                d = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz)
                u = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / d
                v = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / d
                if u > 1e-6 and v > 1e-6 and u + v < 1 - 1e-6:
                    found.add(round(ay, 3))
        return found

    assert grid[1 * 4][3 * 4] == p['height'][p['level'][(3, 1)]], 'one arrives standing on the shaft: it is walked at its level'
    bottoms = [c for c, k in p['kind'].items() if k in ('shaft', 'pit')]
    for j, row in enumerate(grid):
        for i, y in enumerate(row):
            x, z = (i + 0.4) / 4 - 0.5, (j + 0.6) / 4 - 0.5
            if y is not None and p['kind'][(i // 4, j // 4)] != 'shaft':
                assert len(over(x, z)) == 1 and abs(next(iter(over(x, z))) - y) <= 0.004, (i, j, y, over(x, z))
    for c in bottoms:
        level = p['height'][p['level'][c]]
        assert over(c[0] + 0.02, c[1] - 0.31) == {round(level - 0.9, 3)}, 'a shaft and a pit have a bottom and no top there'
        if p['kind'][c] == 'shaft':
            assert level in {round(y, 3) for y in over(c[0] + 0.02, c[1] + 0.07)}, 'the floor goes on under the feet of one who stands on the ladder cell'
    edge = lambda a, b: tuple(sorted((tuple(round(v, 3) for v in a), tuple(round(v, 3) for v in b))))
    count = {}
    for mat, t_ in tris:
        for k in range(3):
            count[edge(t_[k], t_[(k + 1) % 3])] = count.get(edge(t_[k], t_[(k + 1) % 3]), 0) + 1
    wet = {(c, s) for c, s, _ in water}
    loose = []
    for j, row in enumerate(grid):
        for i, y in enumerate(row):
            if y is None or p['kind'][(i // 4, j // 4)] == 'shaft':
                continue
            x0, z0 = i / 4 - 0.5, j / 4 - 0.5
            for side, a, b in (((0, -1), (x0, z0), (x0 + .25, z0)), ((0, 1), (x0, z0 + .25), (x0 + .25, z0 + .25)),
                               ((-1, 0), (x0, z0), (x0, z0 + .25)), ((1, 0), (x0 + .25, z0), (x0 + .25, z0 + .25))):
                if p['kind'].get(((i + side[0]) // 4, (j + side[1]) // 4)) == 'shaft':
                    continue      # the shaft's opening splits these sides at its own line
                if count.get(edge((a[0], y, a[1]), (b[0], y, b[1])), 0) < 2 and ((i // 4, j // 4), side) not in wet:
                    loose.append((i, j, side))
    assert not loose, loose[:8]
    assert {mat for mat, t_ in tris if up(t_) and mat.startswith('sevii_floor')} and {mat for mat, t_ in tris if not up(t_)} == {'sevii_wall', 'sevii_wall_shaft'}


def test_a_ladder_never_stands_where_one_stands():
    """D-1353: RED's body, a box 0.5 wide round the ladder cell's middle and 1.6 high, meets no part of the ladder, and there is floor under his feet."""
    fm = made_up()
    p = cave_plan.plan(fm)
    cell = p['ladders'][0]
    width, depth = 0.83, 0.51      # stand_in.LADDER_SIZE
    x, z = cave_plan.ladder_place(cell, depth)
    assert z <= cell[1] - 0.5, 'on the north edge'
    assert z + depth / 2 < cell[1] - 0.25, 'clear of the body'
    assert abs(x - cell[0]) < 1e-9 and width < 1.0
    going_up = cave_plan.plan(fm, up=[cell])
    assert going_up['kind'][cell] == 'floor' and cell in going_up['top'], 'a ladder that only goes up has no opening'
    assert cave_plan.ladder_place(cell, depth) == (x, z)


def test_no_order_of_flights_and_ledges_contradicts_itself_in_fireReds_caves():
    world = json.load(open(game_data.data_file('world.json', PROTO), encoding='utf-8'))['maps']
    maps = {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}
    caves = cave_plan.row_maps(world)
    assert len(caves) > 80, caves
    said = []
    for mid in caves:
        try:
            cave_plan.plan(maps[mid])
        except Exception as error:      # every cave that cannot be planned is named at once
            said.append(f'{mid}: {type(error).__name__}: {error}')
    assert not said, said


def test_a_ladder_to_a_higher_floor_only_goes_up():
    fm = dict(made_up(), id='made_up_b1f')
    x, z = next(c for c, k in cave_plan.kinds(fm).items() if k == 'shaft')
    assert cave_plan.up_ladders(dict(fm, warps=[dict(at=[x, z], map='made_up_1f')])) == [(x, z)]
    assert cave_plan.up_ladders(dict(fm, warps=[dict(at=[x, z], map='made_up_b2f')])) == []
    assert cave_plan.up_ladders(dict(fm, warps=[dict(at=[x, z], map='a_house')])) == [], 'no floor in the name: it keeps its opening'
    assert cave_plan.filled([[None, 1.0, None], [None, None, None]]) == [[1.0, 1.0, 1.0], [1.0, 1.0, 1.0]]


def test_the_models_rock_over_a_planned_cell_is_cut_to_head_height_on_the_cell_lines():
    band = {(1, 0): (None, 1.5)}
    def area(pieces, corners):
        pts = [[tuple(sum(w * c[a] for w, c in zip(ws, corners)) for a in (0, 1, 2)) for ws in poly] for poly in pieces]
        return pts
    sheet = [(0.0, 0.2, 0.0), (2.0, 0.2, 0.0), (0.0, 0.2, 0.4)]       # a flat rock sheet across cells 0, 1 and 2
    kept = area(cave_plan.cut_pieces(sheet, band), sheet)
    assert all(x <= 0.5 + 1e-6 or x >= 1.5 - 1e-6 for poly in kept for x, _, _ in poly), 'nothing of it stays over the planned cell'
    wall = [(0.8, 0.0, 0.0), (1.2, 0.0, 0.0), (1.0, 3.0, 0.0)]
    assert all(y >= 1.5 - 1e-6 for poly in area(cave_plan.cut_pieces(wall, band), wall) for _, y, _ in poly), 'what stands higher than one head stays'
    on_line = [(1.5, 0.0, -0.4), (1.5, 0.0, 0.4), (1.5, 2.0, 0.0)]
    assert cave_plan.cut_pieces(on_line, band) is None, 'a wall on the cell line is the side of the rock beside the floor'
    assert cave_plan.cut_pieces([(3.0, 0.0, 0.0), (3.4, 0.0, 0.0), (3.0, 0.0, 0.4)], band) is None
    kept_floor = {(1, 0): (0.05, 1.5)}
    assert cave_plan.cut_pieces([(0.8, 0.0, 0.0), (1.2, 0.0, 0.0), (1.0, 0.0, 0.3)], kept_floor) is None, 'a kept cell keeps the floor the model draws'


def test_a_paired_ladder_stands_north_of_the_one_who_arrives():
    import import_letsgo_field as field
    md = dict(shift={}, row=dict(model='made_up'))
    lads = [dict(centre=(3.3, 1.2), parts=[dict(key=(0, 1))])]
    keep, kept = set(), []
    field.stand_ladders_north('made_up', md, lads, {0: ((3, 1), (-0.3, -0.2))}, [((3, 1), 'made_up_2f')], lambda line: None, keep, kept)
    assert md['shift'][(0, 1)][1] * field.SCALE + 1.2 < 1 - 0.25 - 0.25, 'its middle is north of the body by half its depth'
    assert keep == {(0, 1)} and kept[0]['warp'] == [3, 1]


def test_the_setup_row_names_every_map_the_plan_takes():
    here = os.path.dirname(os.path.abspath(__file__))
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        d = json.load(f)
    with open(os.path.join(here, '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'cave-floors-one-plan.json'), encoding='utf-8') as f:
        assert json.load(f)['areas'] == cave_plan.row_maps(d.get('maps', d))


def shapes(rows, behaviour=(), tile=()):
    w = len(rows[0])
    b = dict(BEHAVIOUR, **dict(behaviour))
    t = dict(TILE, **dict(tile))
    return dict(id='made_up_shapes', map_type='MAP_TYPE_UNDERGROUND', tiles=[''.join(t.get(c, '.') for c in r) for r in rows],
                behaviors=[b.get(c, 0) for r in rows for c in r], cells=[3 << 12] * (w * len(rows)), warps=[], tilesets=['primary/general', 'secondary/cave'])


def left_over(p, x, z, y):
    """The share of a flat model triangle pair over cell (x, z) at height y that the cut leaves (1 whole, 0 gone)."""
    band = cave_plan.bands(p)
    a, b, c, d = (x - .5, y, z - .5), (x + .5, y, z - .5), (x + .5, y, z + .5), (x - .5, y, z + .5)
    pieces = [cave_plan.cut_pieces(t, band) for t in ((a, b, c), (a, c, d))]
    return sum(1.0 if q is None else (1.0 if q else 0.0) for q in pieces) / 2


def test_an_ice_floor_with_a_current_beside_it_leaves_no_model_sheet_on_either():
    # Seafoam B3F (s1585-seafoam-b3f-ice-10-9, seafoam-b3f-steps-west): the model's ice stood torn over the floor and in pale sheets over the water
    fm = shapes(['XXXXXXX', 'X..CCCX', 'X..CCCX', 'XXXXXXX'], behaviour={'C': 0x53}.items())
    p = cave_plan.plan(fm)
    assert p['kind'][(3, 1)] == p['kind'][(5, 2)] == 'water', 'a current on a floor tile is water'
    assert (3, 1) not in p['top'] and (1, 1) in p['top']
    y = p['height'][p['level'][(1, 1)]]
    assert left_over(p, 1, 1, y + 0.4) == 0, 'a torn sheet over walked floor goes'
    assert left_over(p, 3, 1, y + 0.4) == 0 == left_over(p, 5, 2, y + 0.4), 'a sheet over the water goes, far from the shore too'
    assert left_over(p, 3, 1, y - 0.6) == 1, 'the bed under the water stays'
    faces, _ = cave_plan.faces(fm, p)
    floors = {(int(q[0][0] + .5), int(q[0][2] + .5)) for k, v in faces.items() if k.startswith('floor') for q in v}
    assert {(1, 1), (2, 1), (1, 2), (2, 2)} <= floors, 'no black hole: every walked cell is laid'


def test_the_cells_by_a_ladder_and_at_a_walls_foot_are_whole():
    # Diglett's Cave north entrance round (6,3): the ladder at (6,4), floor north and beside it, rock at x 8
    fm = shapes(['XXXXXXXXXX', 'X......XXX', 'X......XXX', 'X......XXX', 'X....H.XXX', 'X......XXX', 'XXXXXXXXXX'])
    p = cave_plan.plan(fm)
    y = p['height'][p['level'][(6, 3)]]
    for c in ((6, 3), (6, 4), (5, 4), (5, 3)):
        assert left_over(p, c[0], c[1], y + 0.3) == 0, ('a torn patch round the ladder goes', c)
    faces, _ = cave_plan.faces(fm, p)
    xs = [q[0] for k, v in faces.items() if k.startswith('floor') for f in v for q in f if abs(q[1] - y) < 1e-6 and 2.5 <= q[2] <= 3.5]
    assert max(xs) >= 6.5 + cave_plan.FOOT_REACH - 1e-6, 'the floor goes on under the rock beside it, so the foot meets it'


def test_the_inside_of_a_ladders_shaft_is_dark_never_a_lit_board(tmp_path):
    """lost-cave-ladder (BUG-77727ac2): the sides and bottom of the opening wore the lit rock pictures, over the game's dark shaft: a board under RED's feet."""
    from PIL import Image
    fm = made_up()
    p = cave_plan.plan(fm, hint=lambda x, z: 0.3 * x if z >= 4 else -1.0)
    looks = {}
    for name in ('floor', 'cliff'):
        Image.new('RGB', (4, 4), (200, 160, 100)).save(tmp_path / (name + '.png'))
        looks[name] = (str(tmp_path / (name + '.png')), 1.0)
    _, _, path = cave_plan.lay(str(tmp_path), 'made_up_cave', fm, p, looks)
    y = p['height'][p['level'][(3, 1)]]
    inside = [mat for _, mat, tri in world_fit.glb_triangles(path, materials=True)
              if all(2.5 <= v[0] <= 3.5 and 0.5 <= v[2] <= 1 + cave_plan.OPENING_END + 1e-6 and v[1] <= y + 1e-6 for v in tri) and min(v[1] for v in tri) < y - 0.5]
    assert inside and all(mat.endswith('_shaft') for mat in inside), sorted(set(inside))
    assert max(Image.open(tmp_path / 'shaft_dark.png').convert('RGB').getpixel((0, 0))) < 30


def test_a_boulder_and_the_rubble_beside_it_stand_as_rocks_of_their_size_never_as_wall(tmp_path):
    """sevii-cave-things (BUG-a8589920): Dotted Hole B2F's boulder over a rubble pile touched each other, so both were wall, a block as high as the room."""
    import import_letsgo_rooms as rooms
    import stand_in
    import glb_merge
    rows = ['XXXXX', 'X...X', 'X.X.X', 'X.X.X', 'X...X', 'XXXXX']
    fm = dict(id='made_up_cave', map_type='MAP_TYPE_UNDERGROUND', tiles=rows, behaviors=[0] * 30, cells=[3 << 12] * 30, warps=[],
              tilesets=['primary/general', 'secondary/navel_rock'])
    fm['cells'][2 * 5 + 2] |= 642      # the boulder
    fm['cells'][3 * 5 + 2] |= 643      # the rubble under it
    assert [stand_in.rock_thing(fm, 2, z) for z in (2, 3)] == ['boulder', 'rubble'] and stand_in.rock_thing(fm, 0, 0) is None
    p = cave_plan.plan(fm)
    assert p['kind'][(2, 2)] == p['kind'][(2, 3)] == 'floor' and not cave_plan.wall_cells(p['kind'], {(2, 2), (2, 3)})
    assert (2, 2) in p['top'] and not stand_in.made_wall(fm, set(), set(), 2, 2) and stand_in.made_wall(fm, set(), set(), 0, 0)
    high = {}
    for size in ('boulder', 'rubble'):
        out = str(tmp_path / (size + '.glb'))
        rooms.cave_rock_piece(out, size, (0.7, 0.7, 0.7, 1.0))
        j, b = glb_merge.read(out)
        pts = []
        for mesh in j['meshes']:
            for prim in mesh['primitives']:
                vals, _, _ = glb_merge.accessor_values(j, b, prim['attributes']['POSITION'])
                pts += [vals[i:i + 3] for i in range(0, len(vals), 3)]
        assert min(v[1] for v in pts) == 0 and max(max(abs(v[0]), abs(v[2])) for v in pts) <= 0.5, 'on the floor, inside its cell'
        high[size] = max(v[1] for v in pts)
    assert 0.5 <= high['boulder'] <= 0.9 and high['rubble'] <= 0.3, high


def test_firereds_floor_patch_is_the_floor_in_the_patchs_colour(tmp_path):
    """sevii-cave-things (BUG-a8589920): Altering Cave's sand patch is walked floor, in its own colour on its own cells."""
    import stand_in
    from PIL import Image
    rows = ['XXXXXX', 'X....X', 'X....X', 'XXXXXX']
    fm = dict(id='altering_cave', map_type='MAP_TYPE_UNDERGROUND', tiles=rows, behaviors=[0] * 24, cells=[641 | 3 << 12] * 24, warps=[],
              tilesets=['primary/general', 'secondary/rock_tunnel'])
    for x in (2, 3):
        fm['cells'][6 + x] = 764 | 3 << 12
    assert stand_in.floor_patch(fm, 2, 1) and not stand_in.floor_patch(fm, 1, 1) and not stand_in.floor_patch(fm, 0, 0)
    assert not stand_in.floor_patch(dict(fm, id='rock_tunnel_1f'), 2, 1), 'the same tiles are the plain floor of Rock Tunnel'
    png = str(tmp_path / 'floor.png')
    Image.new('RGB', (4, 4), (200, 200, 200)).save(png)
    looks = dict(floor=(png, 1.0), cliff=(png, 1.0))
    cave_plan.lay(str(tmp_path), 'made_up_cave', fm, cave_plan.plan(fm), looks)
    got = Image.open(str(tmp_path / 'made_up_cave_floor_patch.png')).convert('RGB').getpixel((0, 0))
    assert max(got) < 200, 'darker than the floor beside it'


def test_rock_tunnels_ladder_at_45_21_goes_down_into_an_opening():
    # tunnel-ladder-frame: seen from (43,24) it stood as a low wooden frame on a brown patch; the plan opens a shaft under it
    world = json.load(open(game_data.data_file('world.json', PROTO), encoding='utf-8'))['maps']
    fm = next(m for m in (world.values() if isinstance(world, dict) else world) if m['id'] == 'rock_tunnel_1f')
    up = cave_plan.up_ladders(fm)
    p = cave_plan.plan(fm, up=up)
    assert p['kind'][(45, 21)] == 'shaft' and (45, 21) not in up, 'a ladder to the floor below'
    faces, _ = cave_plan.faces(fm, p)
    y = p['height'][p['level'][(45, 21)]]
    deep = [f for f in faces['floor_shaft'] if all(44.5 <= q[0] <= 45.5 and 20.5 <= q[2] <= 21 + cave_plan.OPENING_END + 1e-6 and q[1] < y - 0.5 for q in f)]
    assert deep, 'the north part of the cell is open and has its bottom far below'
    assert cave_plan.ladder_place((45, 21), 0.2)[1] < 21 + cave_plan.OPENING_END, 'the ladder stands in the opening, north of where one stands'


def test_the_ceiling_over_a_walked_cell_is_left_where_the_model_has_it():
    # pole-across-the-cave (Mt. Moon B2F): ceiling corners pulled down to the floor stood as a pale pole from floor to sky; the plan moves no corner
    fm = shapes(['XXXXX', 'X...X', 'XXXXX'])
    p = cave_plan.plan(fm)
    y = p['height'][p['level'][(2, 1)]]
    ceiling = ((1.6, y + 4.6, 0.7), (2.4, y + 5.5, 0.9), (2.1, y + 4.9, 1.3))
    assert cave_plan.cut_pieces(ceiling, cave_plan.bands(p)) is None


def test_a_bare_wall_cell_is_a_made_block_and_a_lone_rock_is_none():
    """BUG-0b7aa320: Victory Road's rows of wall cells stood as stone drums."""
    fm = made_up()
    p = cave_plan.plan(fm)
    assert cave_plan.wall_cells(p['kind'], {(5, 3), (6, 3), (3, 1)}) == {(5, 3), (6, 3)}
    assert cave_plan.wall_cells({(1, 1): 'rock', (0, 1): 'floor', (2, 1): 'floor', (1, 0): 'floor', (1, 2): 'floor'}, {(1, 1)}) == set(), 'a lone rock stays one'
    out, _ = cave_plan.faces(fm, p, walls={(5, 3), (6, 3)})
    inside = lambda q: all(4.5 <= v[0] <= 6.5 and 2.5 <= v[2] <= 3.5 for v in q)
    flat = lambda q: max(v[1] for v in q) == min(v[1] for v in q)
    lids = [q for q in out['wall'] if flat(q) and inside(q)]
    high = max(p['height']) + 1.0
    assert sorted(lids)[0][0][1] == high and len(lids) == 2, 'one lid a cell, over its neighbours floor'
    assert not any(flat(q) and inside(q) and q[0][1] < high for k, qs in out.items() if k.startswith('floor') for q in qs), 'no floor under the block'
    south = [q for q in out['wall'] if not flat(q) and inside(q) and all(v[2] == 3.5 for v in q)]
    assert len(south) == 2 * cave_plan.RES and {max(v[1] for v in q) for q in south} == {high}, 'its south side on the cell line, up to the lid'


def test_made_rock_carries_its_foot_and_a_floor_none(tmp_path):
    """Rule C (BUG-74a32a17): the game lowers a made-rock vertex toward the ground under it, never under a floor that touches it."""
    from PIL import Image
    import json as json_
    import struct
    import stand_in
    fm = made_up()
    p = cave_plan.plan(fm)
    looks = {}
    for name in ('floor', 'cliff'):
        Image.new('RGB', (4, 4)).save(tmp_path / (name + '.png'))
        looks[name] = (str(tmp_path / (name + '.png')), 1.0)
    _, _, path = cave_plan.lay(str(tmp_path), 'made_up_cave', fm, p, looks, walls={(5, 3), (6, 3)})
    b = open(path, 'rb').read()
    j = json_.loads(b[20:20 + struct.unpack_from('<I', b, 12)[0]])
    marked = {m['name']: 'TEXCOORD_1' in m['primitives'][0]['attributes'] for m in j['meshes']}
    assert marked['wall'] and not any(v for k, v in marked.items() if k.startswith('floor')), marked
    foot = stand_in.foot_of(lambda x, z: 1.0 if z < 2.5 else 0.0)
    assert foot(3.0, 2.5) == 1.0 and foot(3.0, 3.0) == 0.0, 'the higher floor at a step, so a riser under it stays'


def test_a_hole_one_falls_through_is_round_and_dark_in_a_rock_rim_with_the_floor_whole_round_it():
    """sevii-cave-things (BUG-a8589920): the Dotted Hole's fall cells were square lit pits."""
    fm = made_up()
    p = cave_plan.plan(fm)
    x, z = next(c for c, k in p['kind'].items() if k == 'pit')
    y = p['height'][p['level'][(x, z)]]
    out, _ = cave_plan.faces(fm, p)
    mid = lambda q: (sum(v[0] for v in q) / 4 - x, sum(v[2] for v in q) / 4 - z)
    inside = lambda q: abs(mid(q)[0]) < 0.5 and abs(mid(q)[1]) < 0.5
    far = lambda v: math.hypot(v[0] - x, v[2] - z)
    floor = [q for q in out['floor'] if inside(q) and abs(q[0][1] - y) < 1e-9]
    assert floor and min(far(v) for q in floor for v in q) >= cave_plan.HOLE_RADIUS - 1e-6, 'no floor over the hole'
    for corner in ((-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)):
        assert any(abs(v[0] - x - corner[0]) < 1e-6 and abs(v[2] - z - corner[1]) < 1e-6 for q in floor for v in q), 'the floor reaches every corner'
    bottom = [q for q in out['floor_shaft'] if inside(q)]
    assert bottom and all(v[1] < y - 0.5 and far(v) <= cave_plan.HOLE_RADIUS + 1e-6 for q in bottom for v in q), 'dark, far below the floor'
    assert len([q for q in out['wall_shaft'] if inside(q)]) >= 12, 'dark round sides'
    rim = [q for q in out['wall'] if inside(q) and max(v[1] for v in q) > y + 1e-6]
    assert len(rim) >= 12 and all(far(v) <= cave_plan.HOLE_RADIUS + cave_plan.RIM_WIDE + 1e-6 for q in rim for v in q), 'a rock rim'
    assert not any(inside(q) for q in out.get('wall2', ())), 'no lit pit floor'


def test_thin_ice_is_marked_with_cracks_on_its_own_cells_alone():
    """D-1401: a player has to see where one falls through; the floor itself stays as it was."""
    fm = made_up()
    plain = cave_plan.faces(fm, cave_plan.plan(fm))[0]
    w = len(ROWS[0])
    fm['behaviors'][4 * w + 1] = cave_plan.MB_THIN_ICE
    p = cave_plan.plan(fm)
    out, _ = cave_plan.faces(fm, p)
    y = p['height'][p['level'][(1, 4)]]
    assert [k for k in out if k.endswith('_crack')] == ['floor_thin_1_4_crack'] and not [k for k in plain if k.endswith('_crack')]
    cracks = out['floor_thin_1_4_crack']
    assert len(cracks) >= 8 and all(abs(v[0] - 1) < 0.5 and abs(v[2] - 4) < 0.5 and y < v[1] < y + 0.05 for q in cracks for v in q), 'on the cell, just over the floor'
    assert len(out['floor_thin_1_4']) == 16, 'the floor itself is whole'


def test_a_rock_that_stands_free_in_a_made_cave_is_a_stone_on_the_floor_and_no_pillar_of_wall():
    """sevii-cave-things: in the 67 made caves a lone blocked cell stood as a block of wall to the ceiling."""
    import stand_in
    fm = made_up()
    fm['tiles'][2] = 'X..X....X'
    made = dict(fm, lone_rocks=True)
    assert stand_in.made_rock(made, 3, 2) == 'boulder' and stand_in.made_rock(fm, 3, 2) is None
    assert not stand_in.made_wall(made, {}, set(), 3, 2) and stand_in.made_wall(made, {}, set(), 0, 2)
    assert cave_plan.kinds(made)[(3, 2)] == 'floor' and cave_plan.kinds(fm)[(3, 2)] == 'rock', 'floor under it; a model cave is as before'
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'lone_rocks=True' in src and 'size = stand_in.made_rock(lfm, x, z)' in src


def test_the_rock_stairs_of_the_named_caves_rise_in_treads():
    """sevii-cave-things: a stair reads as one when its treads rise (Altering Cave, the Ember Spa, Ruby Path B3F, Summit Path 2F, Navel Rock)."""
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    named = ('altering_cave', 'kindle_road_ember_spa', 'mt_ember_ruby_path_b3f', 'mt_ember_summit_path_2f', 'navel_rock_base', 'navel_rock_fork', 'navel_rock_summit')
    stairs = 0
    for fm in (world.values() if isinstance(world, dict) else world):
        if fm['id'] not in named:
            continue
        p = cave_plan.plan(fm)
        for c, k in p['kind'].items():
            if k == 'ramp':
                stairs += 1
                treads = [cave_plan.sample_height(p, c, 0, j) for j in range(cave_plan.RES)]
                assert all(a - b > 0.05 for a, b in zip(treads, treads[1:])), (fm['id'], c, treads)
    assert stairs >= 18, stairs


def test_cerulean_cave_1fs_flat_grey_sheets_are_cut_by_the_one_plan():
    """BUG-f9134e5a: at (33,16) a sheet of the model's `greenblend01` lay flat along the floor. It is ground to the plan, and its cells are planned floor, so
    every triangle of it over them is cut away and the plan's floor alone is drawn there."""
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    fm = next(m for m in (world.values() if isinstance(world, dict) else world) if m['id'] == 'cerulean_cave_1f')
    p = cave_plan.plan(fm)
    assert cave_plan.stays(True)('greenblend01_com'), 'the sheet is cut with the ground, never carried along as a thing'
    cut = cave_plan.model_cut(p, 1.0, 0.0, 0.0, 0.0)
    for x, z in ((32, 16), (33, 15), (33, 16), (33, 17), (34, 16)):
        assert p['kind'][(x, z)] == 'floor', (x, z)
        sheet = ((x - 0.5, 0.0, z - 0.5), (x + 0.5, 0.0, z - 0.5), (x + 0.5, 0.0, z + 0.5))
        assert cut('greenblend01_com', sheet) == [], ((x, z), cut('greenblend01_com', sheet))


def test_ice_cells_wear_the_floor_in_firereds_ice_colour(tmp_path, monkeypatch):
    """cave-ice: Icefall's ice cells wore the plain rock floor. Laid to its end on the made-up cave (its ice cell is (2, 5))."""
    from PIL import Image
    import stand_in
    import tile_colour
    monkeypatch.setattr(tile_colour, 'cave_rgb', lambda proto, mid: dict(ice=(130, 215, 250)))
    fm = made_up()
    looks = {}
    for name, grey in (('floor', 90), ('cliff', 60)):
        Image.new('RGB', (4, 4), (grey, grey, grey)).save(tmp_path / (name + '.png'))
        looks[name] = (str(tmp_path / (name + '.png')), 1.0)
    written = {}
    real = stand_in.write_faces
    monkeypatch.setattr(stand_in, 'write_faces', lambda path, faces, pictures, rates, **kw: (written.update(pictures), real(path, faces, pictures, rates, **kw)))
    cave_plan.lay(str(tmp_path), 'made_up_cave', fm, cave_plan.plan(fm), looks)
    assert stand_in.colour_far(stand_in.mean_colour(written['floor_ice']), (130, 215, 250)) <= 2
    assert written['floor'] == looks['floor'][0], 'the plain floor keeps its picture'
