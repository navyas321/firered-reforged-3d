"""PIER-DECK-1221 (card route12-deck-join): a bridge that crosses a border at one height stays at that height. Made-up maps, no model. Route 12's pier was
lifted 0.85 for the sake of two land cells at its north end, and the deck then fell 0.83 to 0.00 over the three rows nearest Route 13's border."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import seam_blend  # noqa: E402
import deck_level  # noqa: E402

RES = 4
QUIET = lambda *a: None  # noqa: E731


def rows_map(mid, rows, connections):
    w = len(rows[0])
    return dict(id=mid, tiles=rows, cells=[0] * (w * len(rows)), behaviors=[0] * (w * len(rows)), warps=[], connections=connections, props=[])


def flat(w, h, y):
    return [[y] * (w * RES) for _ in range(h * RES)]


def deck_samples(w_cells, h_cells, x0, x1):
    """The deck's samples (j, i) of a deck column x0..x1 (cells, inclusive) down the whole map, at height 0.0 as the model has them."""
    return {(j, i): 0.0 for j in range(h_cells * RES) for i in range(x0 * RES, (x1 + 1) * RES)}


def made_with_deck(w, h, y, edge, deck_y):
    """A made map whose ground is `y` everywhere; its deck (`edge`: 'up' or 'down') at `deck_y` over the cells x 1..2 (k -0.375..2.375 along)."""
    ks = [(i + 0.5) / RES - 0.5 for i in range(1 * RES, 3 * RES)]
    return dict(res=RES, width=w, height=h, grid=flat(w, h, y), deck_edge={edge: [[k, deck_y] for k in ks]})


def two_borders(ahead_y, ahead_deck):
    """Map a (4 x 12) with a deck column; b (made) to its south with a deck at 0.0; c (made) to its north: land `ahead_y` higher, no deck."""
    a = rows_map('a', ['....'] * 12, [dict(direction='up', map='c', offset=0), dict(direction='down', map='b', offset=0)])
    b = rows_map('b', ['....'] * 4, [dict(direction='up', map='a', offset=0)])
    c = rows_map('c', ['....'] * 4, [dict(direction='down', map='a', offset=0)])
    made = {'b': made_with_deck(4, 4, 0.0, 'up', 0.0), 'c': dict(res=RES, width=4, height=4, grid=flat(4, 4, ahead_y))}
    return a, {'a': a, 'b': b, 'c': c}, made


def test_deck_pair_sets_the_level():
    a, maps, made = two_borders(3.4, None)
    deck_y = deck_samples(4, 12, 1, 2)
    offset, residuals = imp.level_with_sea(a, flat(4, 12, 0.0), RES, maps, made, QUIET, (), None, decks=deck_y)
    assert abs(offset) < 0.005, offset      # the mean of the neighbours' asks is 1.7
    toward_b = [cells for c, cells in residuals if c['map'] == 'b']
    assert not toward_b or all(abs(r) < 0.005 for cells in toward_b for _, r in cells), toward_b      # no residual on the deck samples


def levelled(a, maps, made, deck_y, grid):
    offset, residuals = imp.level_with_sea(a, grid, RES, maps, made, QUIET, (), None, decks=deck_y)
    grid = [[round(v + offset, 3) for v in row] for row in grid]
    rows = {d: deck_level.deck_rows(a, RES, deck_y, d) for d in {c['direction'] for c, _, _, _ in deck_level.deck_pairs(a, RES, deck_y, maps, made)}}
    seam_blend.blend_edges(a, grid, RES, residuals, deck_rows=rows)
    return offset, residuals, grid


def test_deck_rows_stay_flat():
    a, maps, made = two_borders(3.4, None)
    deck_y = deck_samples(4, 12, 1, 2)
    _, _, grid = levelled(a, maps, made, deck_y, flat(4, 12, 0.0))
    last = len(grid) - 1
    for j in range(last - 3 * RES + 1, last + 1):
        for i in range(1 * RES, 3 * RES):
            assert abs(grid[j][i] - grid[last][i]) < 0.005, (j, i, grid[j][i], grid[last][i])      # today a fall of 1.7 over them


def test_land_edge_takes_the_rest():
    a, maps, made = two_borders(3.4, None)
    deck_y = deck_samples(4, 12, 1, 2)
    _, residuals, grid = levelled(a, maps, made, deck_y, flat(4, 12, 0.0))
    toward_c = [cells for c, cells in residuals if c['map'] == 'c']
    assert toward_c and all(abs(r - 3.4) < 0.005 for _, r in toward_c[0]), toward_c
    for i in range(1 * RES, 3 * RES):
        assert abs(grid[0][i] - 3.4) < 0.005, (i, grid[0][i])      # the first row at c meets c's height


def test_two_deck_borders_tilt_straight():
    a = rows_map('a', ['....'] * 10, [dict(direction='up', map='d', offset=0), dict(direction='down', map='b', offset=0)])
    b = rows_map('b', ['....'] * 4, [dict(direction='up', map='a', offset=0)])
    d = rows_map('d', ['....'] * 4, [dict(direction='down', map='a', offset=0)])
    maps = {'a': a, 'b': b, 'd': d}
    made = {'b': made_with_deck(4, 4, 0.0, 'up', 0.0), 'd': made_with_deck(4, 4, 0.4, 'down', 0.4)}
    deck_y = deck_samples(4, 10, 1, 2)
    offset, _, grid = levelled(a, maps, made, deck_y, flat(4, 10, 0.0))
    assert abs(offset - 0.2) < 0.005, offset
    i = 2 * RES
    line = [grid[j][i] for j in range(len(grid))]
    slope = (line[-1] - line[0]) / (len(line) - 1)
    assert all(abs(line[j] - (line[0] + slope * j)) < 0.005 for j in range(len(line))), line      # one straight line
    assert all(abs(line[j + RES] - line[j]) < 0.05 for j in range(len(line) - RES)), line      # no cell-to-cell change over 0.05


def test_deck_cells_are_not_eased():
    a = rows_map('a', ['....'] * 6, [dict(direction='down', map='b', offset=0)])
    b = rows_map('b', ['....'] * 4, [dict(direction='up', map='a', offset=0)])
    maps = {'a': a, 'b': b}
    made = {'b': made_with_deck(4, 4, 0.3, 'up', 0.3)}
    deck_y = deck_samples(4, 6, 1, 2)
    grid = flat(4, 6, 0.0)
    skip = deck_level.deck_cells(a, RES, deck_y, maps, made)
    assert skip, 'a deck pair is there'
    before = [row[:] for row in grid]
    _, left = imp.settle_borders(a, grid, RES, maps, made, log=QUIET, deck_skip=skip)
    for j in range(len(grid)):
        for i in range(1 * RES, 3 * RES):
            assert grid[j][i] == before[j][i], (j, i)      # the deck is untouched
    assert left and all(other == 'b' for other, _, _ in left), left      # and the pair is still named as left
    loose = [row[:] for row in before]
    imp.settle_borders(a, loose, RES, maps, made, log=QUIET)
    assert loose != before      # without the rule the planks are eased


def test_deck_edge_is_written_and_matched():
    a = rows_map('a', ['....'] * 6, [dict(direction='down', map='b', offset=0)])
    deck_y = {(j, i): 0.5 for j in range(5 * RES, 6 * RES) for i in range(1 * RES, 3 * RES)}      # the deck on the south row
    edge = deck_level.deck_edge(a, RES, deck_y)
    assert set(edge) == {'down'} and len(edge['down']) == 2 * RES, edge      # four samples a cell, two cells
    assert all(abs(y - 0.5) < 1e-9 for _, y in edge['down'])
    b = rows_map('b', ['....'] * 4, [dict(direction='up', map='a', offset=0)])
    maps = {'a': a, 'b': b}
    released = {'b': dict(res=RES, width=4, height=4, grid=flat(4, 4, 1.0))}      # a map made by the released importer has no key
    assert deck_level.deck_pairs(a, RES, deck_y, maps, released) == []
    offset, _ = imp.level_with_sea(a, flat(4, 6, 0.0), RES, maps, released, QUIET, (), None, decks=deck_y)
    plain, _ = imp.level_with_sea(a, flat(4, 6, 0.0), RES, maps, released, QUIET, (), None)
    assert offset == plain == 1.0      # edge_level's mean, as today


def test_flood_lift_beats_the_deck():
    rows = ['....'] * 12
    rows[5] = 'W...'      # a water cell: the shore beside it
    a = rows_map('a', rows, [dict(direction='down', map='b', offset=0)])
    b = rows_map('b', ['....'] * 4, [dict(direction='up', map='a', offset=0)])
    maps = {'a': a, 'b': b}
    made = {'b': made_with_deck(4, 4, -1.0, 'up', -1.0)}
    deck_y = deck_samples(4, 12, 1, 2)
    sea = dict(level=-0.5, firered=False)
    offset, residuals = imp.level_with_sea(a, flat(4, 12, 0.0), RES, maps, made, QUIET, (), sea, decks=deck_y)
    assert offset == 0.0, offset      # the sea rule wins: land never under the sea (a model map goes back to its own level)
    toward_b = [cells for c, cells in residuals if c['map'] == 'b']
    assert toward_b and all(abs(r + 1.0) < 0.005 for _, r in toward_b[0]), toward_b      # what is left on the deck is a tilt (step 6), not a bend
    assert deck_level.deck_rows(a, RES, deck_y, 'down') == deck_level.DECK_ROWS_MAX      # over the deck's own run


def test_no_deck_no_change():
    a, maps, made = two_borders(3.4, None)
    plain = imp.level_with_sea(a, flat(4, 12, 0.0), RES, maps, made, QUIET, (), None)
    empty = imp.level_with_sea(a, flat(4, 12, 0.0), RES, maps, made, QUIET, (), None, decks={})
    assert plain == empty
    assert abs(plain[0] - 1.7) < 0.005, plain[0]      # the neighbours' mean, as today


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_') and callable(fn):
            fn()
            print('ok', name)
