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
