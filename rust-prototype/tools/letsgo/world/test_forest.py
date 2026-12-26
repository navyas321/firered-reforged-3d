"""A forest we lay keeps its trees back from the south of a walked cell (make_zone.dressed, TREES_BACK)."""
import make_zone


def test_no_tree_of_a_forest_stands_in_the_four_cells_south_of_a_walked_cell():
    # a path along row 2, wood north and south of it: the camera looks down from the south, and a full tree there hides him
    rows = ['#########'] * 2 + ['.........'] + ['#########'] * 7
    zone = dict(cells=rows, walls=[''.join('t' if c == '#' else ' ' for c in r) for r in rows])
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.3, wall_lift=0.0, wall_big=dict(scale=0.7, lift=0.0),
                 cover=[('grass', 0.01), ('shade', 0.02)])
    out = make_zone.dressed(zone, dress, ground=False)
    cells = lambda model: {(int(p['at'][0]), int(p['at'][2])) for p in out if p['model'] == model}
    near = {(x, z) for x in range(9) for z in (3, 4, 5, 6)}
    assert not cells('tree') & near
    assert cells('grass') == near and cells('shade') == near
    assert any(z == 0 for _, z in cells('tree')) and any(z >= 7 for _, z in cells('tree'))      # the wood stands on, north and farther south
