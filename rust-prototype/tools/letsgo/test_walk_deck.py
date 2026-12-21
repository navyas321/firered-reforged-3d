"""bank-loose-parts (Vermilion's pier and its white slab): a model's own deck has its edges on whole tile numbers, the importer's walk surface on cell boundaries, half a
tile off; the walk surface lay over the deck's half cell and stood out from it. Where a model's own deck (a bridge piece) carries a sample, the walk surface is not drawn over
it: it ends exactly on the deck's edge, at the grid's walking height. Made-up ground, no model, no game files.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_walk_deck.py"""
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import harbour_rules as hr  # noqa: E402
import world_fit  # noqa: E402

RES = 4
GRID = [[0.0] * 16]


def written(quads, decks):
    path = os.path.join(tempfile.mkdtemp(), 'walk.glb')
    info = hr.write_walk(path, quads, {}, [], GRID, RES, decks=decks)
    return [] if info is None else [t for _, t in world_fit.glb_triangles(path)]


def area(tris):
    return sum(abs((b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2])) / 2 for a, b, c in tris)


def samples(cell, columns):
    """the samples of `cell` (x, z) in the given columns (0..RES-1, west to east)."""
    cx, cz = cell
    return {(cz * RES + j, cx * RES + i) for i in columns for j in range(RES)}


def test_1_a_cell_half_under_the_deck_is_laid_only_over_the_other_half():
    # cell (1, 0) spans x 0.5 to 1.5: the deck covers its west two columns (x 0.5 to 1.0), its east edge on the whole number 1.0
    tris = written([((1, 0), 'tile03_01_area09')], samples((1, 0), (0, 1)))
    xs = [v[0] for t in tris for v in t]
    assert min(xs) == 1.0, 'the walk surface starts exactly on the deck edge'
    assert max(xs) == 1.5
    assert abs(area(tris) - 0.5) < 1e-6, 'half the cell'


def test_2_a_cell_wholly_under_the_deck_is_not_laid():
    assert written([((1, 0), 'tile03_01_area09')], samples((1, 0), range(RES))) == []


def test_3_no_deck_is_the_whole_cell_as_before():
    tris = written([((1, 0), 'tile03_01_area09')], None)
    assert abs(area(tris) - 1.0) < 1e-6
    tris = written([((1, 0), 'tile03_01_area09')], set())
    assert abs(area(tris) - 1.0) < 1e-6


def test_4_the_walking_height_does_not_change():
    grid = [[0.05] * 16]
    path = os.path.join(tempfile.mkdtemp(), 'walk.glb')
    hr.write_walk(path, [((1, 0), 'tile03_01_area09')], {}, [], grid, RES, decks=samples((1, 0), (0, 1)))
    ys = {round(v[1], 3) for _, t in world_fit.glb_triangles(path) for v in t}
    assert ys == {0.054}, ys


def test_5_plan_walk_hands_back_the_samples_a_bridge_piece_covers_and_no_others():
    fm = dict(tiles=['....'])
    layers = {}
    for x, name in ((0, 'roadbrige01_area09|roadbrige01_area09'), (1, 'tile03_01_area09|tile03_01_area09')):
        for i in range(RES):
            for j in range(RES):
                layers[(j, x * RES + i)] = [(0.0, 'land', name)]
    orig = hr.classes
    hr.classes = lambda files, w, h, r: (layers, {})
    try:
        decks = set()
        hr.plan_walk(fm, [], [[0.0] * 6], [[False] * (4 * RES)] * RES, RES, decks=decks)
    finally:
        hr.classes = orig
    assert decks == samples((0, 0), range(RES))
