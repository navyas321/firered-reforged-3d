"""Town banks laid flat (D-1365; Celadon (35,6): FireRed has no step there): in a town, a run of blocked ground that would show a riser face to a walked
cell where FireRed has no ledge (the riser skirt's own reader says so) lies at the walked height. A run the model closes with a wall of its own, one a
walked or a ledge cell or water is on, and another town's, stay. FireRed's Celadon tiles; made-up ground."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import register_areas  # noqa: E402

FM = register_areas.world()['celadon']
W, H = len(FM['tiles'][0]), len(FM['tiles'])


def quad(x0, x1, z0, z1, y):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    return [('grass01_com_soil01_com', [a, c, b]), ('grass01_com_soil01_com', [a, d, c])]


def made():
    grid = [[0.0] * W for _ in range(H)]
    for z in (4, 5):
        for x in range(34, 38):
            grid[z][x] = 0.5
    return grid, quad(33.5, 37.5, 3.5, 5.5, 0.5) + quad(33.5, 37.5, 5.5, 7.5, 0.0)


def laid(grid, tris, fm=FM):
    return imp.level_town_banks(fm, grid, 1, tris, log=lambda s: None)


def test_celadon_35_6_the_bank_over_the_walked_row_lies_flat():
    assert FM['tiles'][6][35] == '.' and FM['tiles'][5][35] == 'X'
    grid, tris = made()
    assert laid(grid, tris) == 8
    assert all(grid[z][x] == 0.0 for z in (4, 5) for x in range(34, 38))


def test_a_bank_the_model_walls_itself_stays():
    grid, tris = made()
    walls = []
    for p, q in (((33.5, 5.5), (37.5, 5.5)), ((37.5, 5.5), (37.5, 3.5)), ((37.5, 3.5), (33.5, 3.5)), ((33.5, 3.5), (33.5, 5.5))):
        a, b, c, d = (p[0], 0.5, p[1]), (q[0], 0.5, q[1]), (q[0], 0.0, q[1]), (p[0], 0.0, p[1])
        walls += [('cliff01_com', [a, b, c]), ('cliff01_com', [a, c, d])]
    was = [row[:] for row in grid]
    assert laid(grid, tris + walls) == 0 and grid == was


def test_a_run_by_a_ledge_or_water_stays_and_another_towns():
    for ch in 'LW':
        tiles = list(FM['tiles'])
        tiles[5] = tiles[5][:37] + ch + tiles[5][38:]
        grid, tris = made()
        assert laid(grid, tris, dict(FM, tiles=tiles)) == 0, ch
    grid, tris = made()
    assert laid(grid, tris, dict(FM, id='viridian')) == 0, 'a town not decided stays'


def test_the_import_lays_them_before_the_ground_is_bent():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as f:
        src = f.read()
    assert 'for t in terrain.placed_triangles(' in src and src.index('            level_town_banks(fm, grid, res, [') < src.index('        diff = [[abs(a - b) > 0.004')
