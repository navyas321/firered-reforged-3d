"""Pockets and hollows in the rock round a gate and a building (BUG-5e1a7bc1, design/rock-pockets-and-shelves-design-1231.md): made-up
maps. A boulder's lane in a path is not shut and no cut corner is laid beside a shut walk (rule C); a gate's floor is its way, its legs
stand in FireRed's rock (rule B); the rock knows the gate where it is drawn (rule A); a building's bare cells beside rock are rock (rule D)."""
import pytest

import made_buildings
import made_ground
import make_zone
from test_gate_maps import FACE, Gates, face

KERB = made_ground.KERB


def lane(kind):
    """FireRed's way ('p') runs from a plaza north-west round a rock: a boulder (2, 5), two lane cells, a boulder (2, 2), the lane's head
    (3, 1) that touches the boulder by its corner alone; cut corners (FireRed's 45 degree tiles) join them, as at Navel Rock."""
    cells = ['########',
             '###.####',
             '########',
             '##.#####',
             '##.#####',
             '########',
             '###.####',
             '####....',
             '####....']
    walls = ['rrrrrrrr',
             'rrr rrrr',
             'rrwrrrrr',
             'rr rrrrr',
             'rr rrrrr',
             'rrwrrrrr',
             'rrr rrrr',
             'rrrr    ',
             'rrrr    ']
    floor = [''.join('p' if c == '.' else ' ' for c in row) for row in cells]
    return dict(kind='route', cells=cells, walls=walls, floor=floor, floor_kinds={'p': kind}, heights=[[81] * 8 for _ in cells],
                boulders=[[2, 2, 1, 1], [2, 5, 1, 1]], cuts=[[3, 2, 1], [4, 1, 1], [2, 6, -1], [3, 7, -1]])


def as_the_maker_lays(zone):
    """`zone` laid as the maker lays it: a boulder's cell floor, wearing the floor beside it (make_zone.floored, under_boulders)."""
    stones = {(x, z) for x, z, _, _ in zone['boulders']}
    return made_ground.laid(dict(zone, cells=make_zone.floored(zone['cells'], stones), floor=make_zone.under_boulders(zone)))


@pytest.mark.parametrize('kind', ['sand', 'path'])
def test_a_boulder_s_lane_is_not_shut_whatever_way_it_is_drawn_in(kind):
    """Navel Rock's lanes are FireRed's sand path, kind `path`: boulder_lanes named `sand` alone and the lane's heads were shut as rock."""
    laid = as_the_maker_lays(lane(kind))
    assert [laid['cells'][z][x] for x, z in ((3, 1), (2, 3), (2, 4), (3, 6))] == ['.'] * 4
    assert laid['floor'][6][3] == 'p', 'the walk beside a gate keeps its own ground'


@pytest.mark.parametrize('kind', ['sand', 'path'])
def test_no_cut_corner_is_laid_beside_a_walk_that_was_shut(kind):
    """A laid cut corner shows the ground behind it: with that walk shut it was a pit of three quarters of a cell beside Navel Rock's lid."""
    laid = as_the_maker_lays(lane(kind))
    half = made_ground.surface(laid, {'r': 1.0})
    sides = {(x, z): side for x, z, side in laid['cuts']}
    for (x, z), (high, _) in made_ground.laid_cuts(laid, half).items():
        open_to = [(x - sides[x, z], z), (x, z - 1)]
        assert any(laid['cells'][b][a] == '.' and abs(laid['heights'][b][a] / 100 - high) < 1e-6 for a, b in open_to if b >= 0), (x, z)


def gate_in_a_terrace(above=100):
    zone, zones = face({5: 'cave'}, above=above)
    zone['heights'][FACE - 1] = [31] * len(zone['cells'][0])
    rows, _, taken = make_zone.buildings(zone, zones, Gates(), log=lambda line: None)
    return zone, rows, taken


def test_a_gate_s_floor_is_as_wide_as_its_way():
    """Let's Go cuts the walked floor under its own gate three cells wide (Route 2, 4, 10, 23, measured); the legs stand in the bank.
    Five wide, the floor was a slit of lawn beside each leg, a course under FireRed's terrace: Mt. Ember's and Navel Rock's pockets."""
    zone, rows, taken = gate_in_a_terrace()
    assert {g[0] for g in zone['gate_floors']} == {4, 5, 6}, zone['gate_floors']
    assert {(g[0], g[1]) for g in zone['gate_legs']} == {(3, FACE - 1), (3, FACE), (7, FACE - 1), (7, FACE)}
    assert {(c[0], c[1]) for c in zone['gate_legs']} <= set(taken), 'nothing else is stood under the legs'
    laid = made_ground.laid(zone, taken)
    tops, faces = made_ground.rock_field(laid)
    for x, z, floor in zone['gate_legs']:
        assert laid['cells'][z][x] == '#' and (x, z) in tops or (x, z) in faces, (x, z)
        stands = tops.get((x, z), faces.get((x, z), (0,))[0])
        assert stands >= floor / 100 + KERB - 1e-6, ((x, z), stands)
    half = made_ground.surface(laid, {'r': 1.0})
    for x, z, floor in zone['gate_legs']:
        assert all(half[2 * x + i, 2 * z + j][1] in ('rock', 'lid') for i in (0, 1) for j in (0, 1)), 'no lawn under a leg'


def test_the_rock_knows_the_gate_where_it_is_drawn():
    """The piece is drawn from the door cell's middle, what it covers is counted from that cell's corner: the body was half a cell east and
    south of the gate, the rock rose a cell further east than west (Navel Rock, Four Island) and one of Mt. Ember's blocks stood on the lid."""
    zone, rows, _ = gate_in_a_terrace()
    gate = next(r for r in rows if r['model'] == 'pieces/gate.glb')
    x0, x1, rear, arch, size, x, z = zone['mouth_bodies'][0]
    covers = Gates().building(None, None)[2]
    assert (x0 + x1) / 2 == pytest.approx(x + 0.5), 'the body stands on the door cell as the mouth does'
    assert (x0, x1, rear) == pytest.approx((gate['at'][0] - 0.5 + covers[0], gate['at'][0] - 0.5 + covers[2], gate['at'][2] - 0.5 + covers[1]))
    tops, faces = made_ground.rock_field(made_ground.laid(zone, [(g[0], g[1]) for g in zone['gate_floors']]))
    high = lambda c: tops.get(c, faces.get(c, (0,))[0])
    for v in range(FACE - 1):
        assert [high((x - k, v)) for k in range(1, 5)] == [high((x + k, v)) for k in range(1, 5)], 'row %d: as far west as east' % v


def tower(lot=True):
    """A building's floor (3..5, 2..3) at its door's height, FireRed's own tiles of it past the piece ('?', height 0 in the file, beyond
    any walk's reach) east of it and behind it, rock tops round them."""
    cells = ['########',
             '########',
             '###...##',
             '###...##',
             '########',
             '........']
    walls = ['rrrrrrrr',
             'rr????rr',
             'rr?   ?r',
             'rr?   ?r',
             'rrrr rrr',
             '        ']
    walls = [''.join(' ' if c == '.' else w for c, w in zip(row, wall)) for row, wall in zip(cells, walls)]
    heights = [[181] * 8, [181, 181, 0, 0, 0, 0, 181, 181], [181, 181, 0, 181, 181, 181, 0, 181], [181, 181, 0, 181, 181, 181, 0, 181], [181] * 8, [181] * 8]
    zone = dict(kind='route', cells=cells, walls=walls, tops=['TTTTTTTT', 'TT    TT', 'TT     T', 'TT     T', '        ', '        '],
                floor=['        ', '        ', '   ggg  ', '   ggg  ', '        ', 'gggggggg'], floor_kinds={'g': 'grass'}, heights=heights,
                gate_floors=[[x, z, 181, 'g'] for x in (3, 4, 5) for z in (2, 3)])
    if lot:
        zone['lot_rock'] = made_buildings.bare_by_rock(zone, {(x, z) for x in (3, 4, 5) for z in (2, 3)})
    return zone


def pits(zone):
    """The shut half cells that lie three quarters of a cell or more under three of their four neighbours: a square hole."""
    half = made_ground.surface(made_ground.laid(zone), {'r': 1.0})
    out = []
    for (i, j), (high, role) in half.items():
        if zone['cells'][j // 2][i // 2] != '#':
            continue
        around = [half[q][0] for q in ((i + 2, j), (i - 2, j), (i, j + 2), (i, j - 2)) if q in half]
        if sum(h >= high + 0.75 for h in around) >= 3:
            out.append((i // 2, j // 2))
    return sorted(set(out))


def test_a_building_s_bare_cells_beside_rock_are_rock_and_no_pit():
    """The Trainer Tower's piece is narrower than FireRed's tower: its tiles east of the piece lay at the file's 0, square pits 3.8 deep."""
    zone = tower()
    assert sorted(map(tuple, zone['lot_rock'])) == [(2, 1), (2, 2), (2, 3), (3, 1), (4, 1), (5, 1), (6, 2), (6, 3)], 'each in a corner of the rock'
    assert pits(zone) == []
    tops, faces = made_ground.rock_field(made_ground.laid(zone))
    assert all(faces[c][0] >= 2.81 - 1e-6 and faces[c][1] == 'rock' for c in map(tuple, zone['lot_rock'])), faces


def test_a_bare_cell_joins_no_two_tops():
    """Handed to the ring as rock, a bare cell is no link between two masses for FireRed's drawn order (tiered): every top keeps its height."""
    with_, without = (made_ground.rock_field(made_ground.laid(tower(lot)))[0] for lot in (True, False))
    assert with_ == without


def test_a_building_with_no_rock_beside_its_bare_cells_keeps_them():
    zone = tower()
    zone = dict(zone, walls=[row.replace('r', 't') for row in zone['walls']])
    assert made_buildings.bare_by_rock(zone, {(x, z) for x in (3, 4, 5) for z in (2, 3)}) == []


def test_a_bare_cell_with_rock_on_one_side_alone_stays_the_lot():
    """One Island's Center has FireRed's own tiles round its piece, lawn beside a rock: they are no corner of the rock and stay lawn."""
    cells = ['########', '##...###', '########', '........']
    walls = ['r??????r', 'r?   ??r', '        '[:8].replace(' ', '?'), '        ']
    walls[2] = '????????'
    zone = dict(kind='town', cells=cells, walls=walls)
    assert made_buildings.bare_by_rock(zone, {(2, 1), (3, 1), (4, 1)}) == []


def test_a_ledge_s_face_reads_no_sea_as_its_upper_ground():
    """added_cells._behind_faces took the next cell that is not shut in the row for a ledge's upper ground: past a whole mountain that is
    the sea, and 80 cells of the Trainer Tower's place lay at the sea's height in the file (BUG-5e1a7bc1's square hollows)."""
    import added_cells
    rows = ['######~', '.##.##~']      # the upper row: rock from the face to the sea, rock west of it too
    place = dict(tilesets=['primary/general'], cells=[0, added_cells.LEDGE_WEST_FACE, 0, 0, 0, 0, 0,
                                                      0, added_cells.LEDGE_WEST_FACE, 0, 0, 0, 0, 0])
    heights = {(0, 1): 31, (3, 1): 81, (6, 0): 0, (6, 1): 0}
    assert added_cells._behind_faces(place, 7, 2, rows, heights) == {(1, 1): 81, (2, 1): 81}
