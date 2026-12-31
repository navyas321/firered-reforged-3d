"""D-1557: inside the camera's arc a zone's own side still shows: where nothing lies past an outdoor zone's edge its ground is carried down and
out, and a side that is water is named for the game to carry its sheet on."""
import skirt

ZONE = dict(zone='a', kind='route', width=4, height=3, cells=['....', '.##.', '~~~~'], heights=[[0, 0, 0, 0], [0, 0, 0, 100], [-50] * 4], joins=[])


def test_a_side_is_open_where_neither_the_zone_s_model_nor_a_neighbour_lies_past_it():
    assert skirt.open_sides(ZONE, set()) == ['north', 'south', 'west', 'east']
    covered = {(-1 - d, z) for d in range(6) for z in range(3)}      # Let's Go's own surroundings to the west
    assert skirt.open_sides(ZONE, covered) == ['north', 'south', 'east']
    # a join as the zone files write it (`side`; the maker read `dir` and saw none)
    assert skirt.open_sides(dict(ZONE, joins=[dict(to='b', side='north')]), covered) == ['south', 'east']
    assert skirt.open_sides(dict(ZONE, kind='room'), set()) == []


def test_the_ground_is_carried_down_and_out_from_each_edge_cell_and_water_is_named_instead():
    cells, sea = skirt.skirt(ZONE, ['north', 'south', 'east'], reach=3)
    assert sea == ['south']
    north = sorted(c for c in cells if c[1] < 0)
    assert [(x, z) for x, z, _ in north] == [(x, z) for x in range(4) for z in (-3, -2, -1)]
    assert [y for x, z, y in north if x == 0] == sorted([y for x, z, y in north if x == 0]) and north[-1][2] < 0      # lower the further out
    east = {(x, z): y for x, z, y in cells if x >= 4}
    assert set(east) == {(x, z) for x in (4, 5, 6) for z in (0, 1)}      # not beside the water cell
    assert east[(4, 1)] > east[(4, 0)] + 0.9      # from each edge cell's own height


def test_ground_covers_the_cells_under_its_flat_faces_alone():
    flat = (0, [(-2, 0, 0), (0, 0, 0), (-2, 0, 2)], None)
    wall = (0, [(5, 0, 0), (5, 2, 0), (5, 0, 2)], None)
    assert skirt.covered([flat, wall]) == {(-2, 0), (-2, 1), (-1, 0)}


def test_the_maker_stands_the_carried_ground_as_pieces_and_names_the_sea_side():
    import make_zone
    pieces, sea = make_zone.carried(ZONE, set(), 'pieces/ground.glb')
    assert sea == ['south'] and pieces and {p['model'] for p in pieces} == {'pieces/ground.glb'}
    assert all(not (0 <= p['at'][0] < 4 and 0 <= p['at'][2] < 3) for p in pieces), 'all outside the zone'
    assert make_zone.carried(dict(ZONE, kind='room'), set(), 'pieces/ground.glb') == ([], [])


def test_a_neighbour_narrower_than_the_side_leaves_the_rest_of_it_carried():
    """Vermilion's south: a small harbour is joined there, the sea goes on past the rest of the side and no ground is carried over the harbour."""
    zone = dict(ZONE, joins=[dict(to='b', side='north', offset=[0, -3])])
    zones = dict(b=dict(width=1, height=3))
    assert skirt.open_sides(zone, set(), zones) == ['north', 'south', 'west', 'east']
    cells, _ = skirt.skirt(zone, ['north'], reach=1, zones=zones)
    assert sorted(x for x, _, _ in cells) == [1, 2, 3]
    assert skirt.open_sides(zone, set(), dict(b=dict(width=4, height=3))) == ['south', 'west', 'east']
    assert skirt.open_sides(zone, set()) == ['south', 'west', 'east']


def test_a_step_of_the_carried_ground_hides_the_sky_under_it(monkeypatch, tmp_path):
    """The carried ground is one-cell pieces, each lower than the one before: flat sheets showed the sky between them from the side."""
    import make_zone
    from test_made_land import faces, source
    made = []
    monkeypatch.setattr(make_zone, 'zone_glb', lambda model, *rest: (made.append(model), (b'piece', None))[1])
    monkeypatch.setattr(make_zone, 'worn', lambda data: set())
    (tmp_path / 'pieces').mkdir()
    make_zone.ground_tile(source(), {}, None, str(tmp_path))
    middle = (1.5, 1.5)
    walls = {}
    for _, corners, _ in faces(made[0]):
        low = min(c[1] for c in corners)
        if low < -1e-6:      # a face that hangs below the sheet: which side of the cell, and that it looks out of it
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = corners
            n = ((by - ay) * (cz - az) - (bz - az) * (cy - ay), (bx - ax) * (cy - ay) - (by - ay) * (cx - ax))
            out = (round((ax + bx + cx) / 3 - middle[0], 1), round((az + bz + cz) / 3 - middle[1], 1))
            assert n[0] * out[0] + n[1] * out[1] > 0
            side = 'x' if abs(out[0]) > abs(out[1]) else 'z'
            walls[side, out[0 if side == 'x' else 1] > 0] = low
    assert len(walls) == 4 and all(low <= -1.0 for low in walls.values())


def _added(width, height, border, joins=(), **more):
    return dict(zone='z', kind='route', width=width, height=height, cells=['.' * width] * height, border=border, joins=list(joins), **more)


def test_past_a_join_that_covers_half_a_side_the_border_stands():
    three = _added(24, 40, 'tttt', [dict(to='bond', side='west', offset=[-96, 0])])
    got = {(x, z): k for x, z, k, _ in skirt.past(three, dict(bond=_added(96, 20, '~~~~')))}
    assert got[(-1, 20)] == got[(-1, 39)] == got[(-11, 39)] == 't'
    assert (-22, 30) not in got      # 11 south of the sea neighbour, 22 west of this one: the nearer place's
    assert not any((-1, z) in got for z in range(20))


def test_the_border_repeats_as_fire_red_s_two_by_two():
    got = {(x, z): k for x, z, k, _ in skirt.past(_added(4, 24, 't.~r'), {})}
    assert [got[c] for c in ((-1, 20), (-2, 20), (-1, 21), (-2, 21))] == ['.', 't', 'r', '~']      # border[(x & 1) + 2 * (z & 1)]


def test_the_border_reaches_as_far_south_as_north():
    got = {(x, z) for x, z, _, _ in skirt.past(_added(4, 4, 'tttt'), {})}
    assert (-22, 0) in got and (-23, 0) not in got and (25, 3) in got and (26, 3) not in got and (0, -22) in got and (0, 25) in got and (0, 26) not in got
    assert (-22, -22) in got and (25, 25) in got and (-22, 25) in got      # the corners
    import math
    pitch, boom, lift, lens, wide = math.radians(32), 10.5, 1.15, math.radians(34.5), math.radians(58)
    eye, back = lift + boom * math.sin(pitch), boom * math.cos(pitch)
    at = lambda angle: (eye / math.tan(angle) - back, eye / math.sin(angle) * math.cos(angle - pitch) * math.tan(wide / 2))
    far, side = at(pitch - lens / 2)
    assert skirt.BORDER_REACH == math.ceil(math.hypot(far, side))      # the picture's far corner, at any turn: south as north


def test_the_ring_s_grid_is_as_deep_south_as_north(monkeypatch):
    """BUG-5e1a7c5d: through make_zone.bordered to its pieces: a 4 by 3 place's ring is its own height and the reach twice."""
    import make_zone
    seen = []
    monkeypatch.setattr(make_zone, 'dressed', lambda ring, dress, **kw: seen.append(ring) or [])
    make_zone.bordered(_added(4, 3, 'tttt'), 'tile', {}, {})
    assert (seen[0]['width'], seen[0]['height']) == (48, 3 + 44)
    got = {(x, z) for x, z, _, _ in skirt.past(_added(4, 3, 'tttt'), {})}
    assert (0, 3 + 21) in got and (-22, 3 + 21) in got


def test_a_cell_past_two_places_edges_is_laid_once_land_over_sea():
    land = _added(4, 4, 'tttt', [dict(to='s', side='north', offset=[0, -4])])
    sea = _added(4, 4, '~~~~', [dict(to='l', side='south', offset=[0, 4])])
    zones = dict(l=land, s=sea)
    a = {(x, z) for x, z, _, _ in skirt.past(land, zones)}
    b = {(x, z + -4) for x, z, _, _ in skirt.past(sea, zones)}      # in the first place's cells
    assert not a & b and (-1, 0) in a and (-1, -2) in b
    assert (-1, -1) in b or (-1, -1) in a
    tie = [zone for zone, cells in (('l', a), ('s', b)) if (-1, -1) in cells]
    assert len(tie) == 1


def test_every_side_whose_edge_is_water_is_a_sea_side_whatever_lies_behind_its_outermost_row():
    """BUG-5e1a7c5e, Routes 13 and 18: the south ends in water behind a shut row, or the grid runs on blank past the water."""
    shut = dict(kind='route', width=6, height=7, cells=['#.....', '#.....', '      ', '      ', '      ', '   ~~#', '   ###'])
    assert skirt.water_sides(shut) == ['south']
    blank = dict(kind='route', width=6, height=5, cells=['......', '......', '~~~~~#', '      ', '      '])
    assert 'south' in skirt.water_sides(blank)
    land = dict(kind='route', width=4, height=3, cells=['~~~~', '....', '....'])
    assert skirt.water_sides(land) == ['north']
    assert skirt.water_sides(dict(blank, kind='cave')) == []
    joined = dict(blank, joins=[dict(side='south', to='other')])
    assert 'south' not in skirt.water_sides(joined)


def test_no_ground_is_carried_past_a_water_side_from_the_shut_row_that_frames_the_water():
    # Route 13: the route ends in a shut column and row past its water; ground carried out from them stood on the far sea (BUG-5e1a7c5e)
    rows = ['..~~~~~#', '..~~~~~#', '..~~~~~#', '########']
    zone = {'zone': 'z', 'kind': 'route', 'width': 8, 'height': 4, 'cells': rows, 'heights': [[0] * 8 for _ in rows]}
    cells, _ = skirt.skirt(zone, ['south', 'east'], reach=2)
    assert not [c for c in cells if c[0] >= 8]                                     # nothing past the east side
    assert sorted({c[0] for c in cells if c[1] >= 4}) == [0, 1]                     # past the land of the south, none past its water
    land = dict(zone, cells=['.......#'] * 3 + ['########'])                       # a side of land carries its ground as ever
    assert [c for c in skirt.skirt(land, ['east'], reach=1)[0]]
