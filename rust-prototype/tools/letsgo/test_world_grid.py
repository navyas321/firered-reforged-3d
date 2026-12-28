"""2.0.0, the world's reader: collision to a grid with heights, ledges, water, tall grass and the walked ground (world/grid.py), on
made-up triangles."""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from world import grid, madeup  # noqa: E402


def tris(*quads):
    return np.array([t for q in quads for t in q], float)


def flat(x0, z0, x1, z1, y=0.0):
    return madeup.quad(x0, z0, x1, z1, y)


def wall(x0, z0, x1, z1):
    """The four sides of an upright prism on the ground outline x0..x1, z0..z1."""
    corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    out = []
    for (ax, az), (bx, bz) in zip(corners, corners[1:] + corners[:1]):
        out += [[(ax, -100, az), (bx, -100, bz), (bx, 100, bz)], [(ax, -100, az), (bx, 100, bz), (ax, 100, az)]]
    return out


def made(floor, walls, w=4, h=4, **kw):
    return grid.cells([10, -4], w, h, floor, walls, **kw)


def at(x, z):
    """Units of the corner of the made zone's cell (x, z)."""
    return (10 + x) * 100, (-4 + z) * 100


def whole(y=0.0):
    return flat(*at(0, 0), *at(4, 4), y)


def rows(g, walked=None):
    everywhere = {(x, z) for z, r in enumerate(g['free']) for x, v in enumerate(r) if v}
    return grid.write_rows(g, everywhere if walked is None else walked)[0]


def test_floor_is_walked_bare_cells_are_blank_and_a_wall_over_a_cell_blocks_it():
    x, z = at(1, 1)
    g = made([('col_ground', tris(flat(*at(0, 0), *at(4, 3))))], [('col_wall', tris(wall(x + 10, z + 10, x + 90, z + 90),
                                                                                   wall(x + 30, z + 30, x + 70, z + 70)))])
    assert rows(g) == ['....', '.#..', '....', '    ']


def test_a_thin_line_across_a_cell_leaves_it_walked():
    x, z = at(1, 1)
    g = made([('col_ground', tris(whole()))], [('col_wall', tris(wall(x, z, x + 100, z + 10)))])
    assert rows(g)[1] == '....'


def test_the_floors_kind_and_height_are_those_of_the_highest_floor_at_the_middle():
    g = made([('col_ground', tris(whole())), ('col_carpet', tris(flat(*at(1, 0), *at(3, 1), 0.0))), ('col_tile', tris(flat(*at(0, 3), *at(1, 4), 50.0)))], [])
    cells, kinds, floor = grid.write_rows(g, set())
    assert [kinds[c] for c in floor[0]] == ['ground', 'carpet', 'carpet', 'ground']
    assert kinds[floor[3][0]] == 'tile' and g['heights'][3] == [50, 0, 0, 0]


def test_a_sloped_floor_gives_the_height_at_the_cells_middle():
    (x0, z0), (x1, z1) = at(0, 0), at(4, 4)
    slope = [[(x0, 0, z0), (x1, 200, z0), (x1, 200, z1)], [(x0, 0, z0), (x1, 200, z1), (x0, 0, z1)]]
    assert made([('col_ground', tris(slope))], [])['heights'][2] == [25, 75, 125, 175]


def test_sea_is_water_and_not_walked():
    g = made([('col_grass', tris(whole())), ('col_sea', tris(flat(*at(0, 2), *at(2, 4), -50.0)))], [])
    assert rows(g) == ['....', '....', '~~..', '~~..']


def ledge(x0, z, x1):
    """A thin wall 25 units deep astride the line z, as a ledge is."""
    return wall(x0, z - 15, x1, z + 10)


def test_a_ledge_is_the_cell_below_its_line_jumped_towards_the_lower_floor():
    (x, line) = at(1, 2)
    north_high = [('col_ground', tris(flat(*at(0, 0), *at(4, 2), 50.0), flat(*at(0, 2), *at(4, 4), 0.0)))]
    g = made(north_high, [('col_jump', tris(ledge(x, line, x + 200)))])
    assert rows(g) == ['....', '....', '.vv.', '....']
    south_high = [('col_ground', tris(flat(*at(0, 0), *at(4, 2), 0.0), flat(*at(0, 2), *at(4, 4), 50.0)))]
    assert rows(made(south_high, [('col_jump', tris(ledge(x, line, x + 200)))])) == ['....', '.^^.', '....', '....']
    assert rows(made([('col_ground', tris(whole()))], [('col_jump', tris(ledge(x, line, x + 100)))]))[2] == '.v..', 'level: south'


def test_a_ledge_running_north_and_south_is_jumped_east_or_west():
    x, z = at(2, 0)
    g = made([('col_ground', tris(flat(*at(0, 0), *at(2, 4), 0.0), flat(*at(2, 0), *at(4, 4), 50.0)))],
             [('col_jump', tris(wall(x - 15, z, x + 10, z + 100)))])
    assert rows(g)[0] == '.<..'


def test_tall_grass_is_the_cells_a_placed_patch_covers():
    g = made([('col_ground', tris(whole()))], [], patches=tris(flat(*at(2, 1), *at(4, 2))))
    assert g['grass'] == {(2, 1), (3, 1)}


def frames(**zones):
    return {k: dict(area='a', origin=list(v), width=4, height=4) for k, v in zones.items()}


def test_the_walked_ground_is_what_one_reaches_from_where_one_is_set_down_across_joins():
    fence = [('col_wall', tris(wall(*at(2, -1), at(3, 0)[0], at(0, 5)[1])))]      # a whole column of blocked cells
    town = made([('col_ground', tris(whole()))], fence)
    road = grid.cells([10, -8], 4, 4, [('col_ground', tris(flat(*at(0, -4), *at(4, 0))))], [])
    seen = grid.reach({'town': town, 'road': road}, frames(town=(10, -4), road=(10, -8)), [('town', 0, 3)])
    assert (1, 0) in seen['town'] and (1, 3) in seen['road'] and (3, 3) in seen['road']
    assert (3, 1) in seen['town'], 'round the fence by the road'
    alone = grid.reach({'town': town}, frames(town=(10, -4)), [('town', 0, 3)])
    assert (3, 1) not in alone['town'], 'beyond the fence, no way round'
    assert rows(town, alone['town']) == ['..##'] * 4


def test_the_inside_of_a_house_is_not_walked_though_its_outline_leaves_every_cell_half_free():
    house = [('col_sky', tris(wall(*at(1, 1), *at(3, 3))))]
    town = made([('col_ground', tris(whole()))], house)
    seen = grid.reach({'town': town}, frames(town=(10, -4)), [('town', 0, 0)])['town']
    assert not {(1, 1), (2, 1), (1, 2), (2, 2)} & seen and (0, 1) in seen and (3, 3) in seen


def test_the_cell_one_is_set_down_on_does_not_carry_one_into_the_house_it_straddles():
    (x0, z0), (x1, _) = at(1, 1), at(3, 1)
    house = [('col_sky', tris(wall(x0, z0, x1, at(0, 2)[1] + 70)))]      # its front runs through row 2
    town = made([('col_ground', tris(whole()))], house)
    seen = grid.reach({'town': town}, frames(town=(10, -4)), [('town', 1.5, 2.9)])['town']
    assert (1, 1) not in seen and (2, 1) not in seen and (1, 3) in seen


def test_a_ledge_at_a_walls_end_opens_no_way_through_the_wall():
    x, line = at(2, 2)
    town = made([('col_ground', tris(flat(*at(0, 0), *at(4, 2), 50.0), flat(*at(0, 2), *at(4, 4), 0.0)))],
                [('col_wall', tris(wall(x, at(0, -1)[1], x + 10, at(0, 5)[1]))), ('col_jump', tris(ledge(x, line, x + 200)))])
    seen = grid.reach({'town': town}, frames(town=(10, -4)), [('town', 3.5, 0.5)])['town']
    assert (3, 3) in seen and (0, 0) not in seen and (1, 3) not in seen


def test_cells_that_are_a_neighbours_are_taken_out_of_a_grid_and_are_not_walked():
    g = made([('col_ground', tris(whole()))], [], patches=tris(flat(*at(0, 0), *at(4, 1))))
    grid.blank(g, [(2, 0), (3, 0)])
    seen = grid.reach({'town': g}, frames(town=(10, -4)), [('town', 0, 0)])['town']
    assert rows(g, seen)[0] == '..  ' and g['grass'] == {(0, 0), (1, 0)} and (2, 0) not in seen


def test_a_cell_the_zones_own_pack_has_no_floor_on_takes_a_neighbours():
    g = made([('col_ground', tris(flat(*at(2, 0), *at(4, 4))))], [])
    other = made([('col_grass', tris(flat(*at(0, 0), *at(3, 4), 50.0)))], [('col_wall', tris(wall(*at(0, 3), at(1, 0)[0], at(0, 4)[1])))])
    grid.fill(g, other)
    assert g['floor'][0] == ['grass', 'grass', 'ground', 'ground'] and g['heights'][0] == [50, 50, 0, 0], 'its own floor stays its own'
    seen = grid.reach({'town': g}, frames(town=(10, -4)), [('town', 3.5, 0.5)])['town']
    assert (0, 0) in seen and (1, 3) in seen


def test_a_caves_pool_is_water_too():
    g = made([('col_ore', tris(whole())), ('col_poolhanada', tris(flat(*at(0, 3), *at(4, 4), -50.0)))], [])
    assert rows(g)[3] == '~~~~'


def islands(rows):
    """A made grid from characters: '.' free ground, '~' water, '#' neither."""
    ground = np.array([[c == '.' for c in r] for r in rows])
    return {'samples': np.repeat(np.repeat(ground, 4, 0), 4, 1), 'water': [[c == '~' for c in r] for r in rows]}


def test_a_story_pokemons_island_that_a_surfer_lands_on_is_walked_and_nothing_else():
    rows = ['..~~..#..', '..~~..#..', '~~~~~~#..']
    frames = {'z': dict(area='a', origin=[0, 0], width=9, height=3)}
    grids = {'z': islands(rows)}
    walked = grid.reach(grids, frames, [('z', 0.5, 0.5)])
    # the island at 4..5 lies over the water; the one at 7..8 is walled off from all water; a Pokemon stands on each
    got = grid.landed(grids, frames, walked, [('z', 4.5, 0.5), ('z', 7.5, 0.5)])
    assert got == {'z': {(4, 0), (5, 0), (4, 1), (5, 1)}}
    assert grid.landed(grids, frames, walked, []) == {}, 'no Pokemon, no ground (an item alone floods nothing)'


def test_no_ledge_cell_is_written_as_tall_grass():
    """Route 1, made (11..14, 8): the game reads a grass cell as tall grass, so a ledge in the list could not be jumped."""
    found = {(0, 0), (1, 0), (2, 0), (3, 0), (0, 1)}
    assert grid.met_grass(found, found - {(0, 1)}, {(3, 0)}, ['.v<>'[:4], '....']) == [[0, 0]]
