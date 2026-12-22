"""kanto-steps: a blocked cell two maps share along their border has ONE height on both, the walked level that ends its run along the border, whichever
map is made first. Made-up maps."""
import import_letsgo_field as ilf

RES = 2


def side(mid, other, direction, high):
    """A map four cells long beside `other`: walked at both ends' open cell 0, blocked from cell 1 on; its model lifts blocked cell 2 to `high`."""
    tiles = ['.', 'X', 'X', 'X']
    fm = dict(id=mid, tiles=tiles, connections=[dict(map=other, direction=direction, offset=0)])
    grid = [[1.0] * RES for _ in range(4 * RES)]
    for j in range(2 * RES, 3 * RES):
        grid[j] = [high] * RES
    return fm, grid


def cell(grid, z):
    return grid[z * RES][0]


def test_a_shared_blocked_border_cell_has_one_height_on_both_maps_in_either_order():
    for first in (0, 1):
        sides = [side('route_west', 'route_east', 'right', 2.26), side('route_east', 'route_west', 'left', 1.0)]
        maps = {fm['id']: fm for fm, _ in sides}
        made = {}
        for fm, grid in (sides[first], sides[1 - first]):
            ilf.level_rock_borders(fm, grid, RES, maps, made, log=lambda *a: None)
            made[fm['id']] = dict(res=RES, grid=grid)
        assert [cell(made['route_west']['grid'], z) for z in range(4)] == [cell(made['route_east']['grid'], z) for z in range(4)] == [1.0] * 4


def test_a_border_with_no_walked_cell_on_both_sides_is_left():
    fm, grid = side('route_west', 'route_east', 'right', 2.26)
    fm['tiles'] = ['X'] * 4
    other = dict(id='route_east', tiles=['X'] * 4, connections=[])
    assert ilf.level_rock_borders(fm, grid, RES, {'route_east': other}, {}, log=lambda *a: None) == 0 and cell(grid, 2) == 2.26
