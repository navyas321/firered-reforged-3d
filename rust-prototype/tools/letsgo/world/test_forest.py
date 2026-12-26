"""A forest we lay keeps its trees back from the south of a walked cell (make_zone.dressed, TREES_BACK)."""
import make_zone


def test_no_tree_of_a_forest_stands_in_the_four_cells_south_of_a_walked_cell():
    # a path along row 2, wood north and south of it: the camera looks down from the south, and a full tree there hides him
    rows = ['#########'] * 2 + ['.........'] + ['#########'] * 7
    zone = dict(cells=rows, walls=[''.join('t' if c == '#' else ' ' for c in r) for r in rows])
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.3, wall_lift=0.0, wall_big=dict(scale=0.7, lift=0.0),
                 cover=dict(period=2, cells={(0, 0): [('grass', 0.01, 0.2, 0.3, 0.4)], (1, 0): [('rock', 0.02, 0.6, 0.5, 0.45), ('grass', 0.01, 0.9, 0.9, 0.2)],
                                             (0, 1): [('bush', 0.0, 0.5, 0.5, 1.1)]}))
    out = make_zone.dressed(zone, dress, ground=False)
    cells = lambda model: {(int(p['at'][0]), int(p['at'][2])) for p in out if p['model'] == model}
    near = {(x, z) for x in range(9) for z in (3, 4, 5, 6)}
    assert not cells('tree') & near
    assert cells('grass') | cells('rock') | cells('bush') <= near and cells('grass') and cells('rock')
    assert any(z == 0 for _, z in cells('tree')) and any(z >= 7 for _, z in cells('tree'))      # the wood stands on, north and farther south


def test_the_low_cover_is_let_s_go_s_patch_as_it_lies_not_one_piece_at_every_cell_s_middle():
    """Seen 12-25: the same rock at the middle of every cell, in rows and columns like a planted field."""
    rows = ['.' * 16] + ['#' * 16] * 4
    zone = dict(cells=rows, walls=[''.join('t' if c == '#' else ' ' for c in r) for r in rows])
    patch = {(0, 0): [('grass', 0.01, 0.2, 0.3, 0.4)], (2, 1): [('rock', 0.02, 0.6, 0.5, 0.45)], (1, 3): [('bush', 0.0, 0.5, 0.5, 1.1)]}
    dress = dict(floor=dict(ground='g'), wall='tree', wall_scale=0.3, wall_lift=0.0, wall_big=dict(scale=0.7, lift=0.0), cover=dict(period=4, cells=patch))
    out = [p for p in make_zone.dressed(zone, dress, ground=False) if p['model'] in ('grass', 'rock', 'bush')]
    spots = {(round(p['at'][0] % 1, 2), round(p['at'][2] % 1, 2)) for p in out}
    assert len(spots) > 3 and len({p['turn'] for p in out}) > 1, spots
    assert len(out) < 16 * 4, 'where Let\'s Go has bare floor, so have we'
    # nothing wider than its cell reaches over the walked row
    assert not [p for p in out if p['model'] == 'bush' and p['at'][2] - 1.1 < 1]
