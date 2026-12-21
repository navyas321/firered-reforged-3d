"""GRID-EDGES-1221 part 2: a walked cell the levelling moved holds no step inside (hand-made grids, pure Python). The column is Viridian's west exit (x 2.12, z 16.6 to 19.9)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as f

RES = 4
COLUMN = [3.57, 3.60, 3.65, 3.73, 3.80, 3.87, 3.79, 4.39, 4.33, 4.09, 4.04, 4.17, 5.30, 5.30, 5.30, 5.30]      # cells 0..3 (z 17, 18, 19 and the blocked row 20), 4 samples each
LEVEL = [3.5] * 7 + [4.5] * 5 + [5.3] * 4                                                                            # what the model had: its cliff line between samples 6 and 7


def fm_of(rows, connections=()):
    return {'id': 't', 'tiles': rows, 'connections': list(connections)}


def grids(width=3):
    return [[v] * (width * RES) for v in COLUMN], [[v] * (width * RES) for v in LEVEL]


def rows():
    return ['...', '...', '...', 'XXX']


def biggest_step(g, cells=12):
    """The largest step between two samples side by side, both in the three walked rows of cells."""
    n = cells
    best = 0.0
    for j in range(n):
        for i in range(len(g[0])):
            if i + 1 < len(g[0]):
                best = max(best, abs(g[j][i] - g[j][i + 1]))
            if j + 1 < n:
                best = max(best, abs(g[j][i] - g[j + 1][i]))
    return best


def test_a_levelled_cell_that_holds_the_old_bank_inside_is_made_a_ramp():
    fm = fm_of(rows())
    g, level = grids()
    assert round(biggest_step(g), 2) == 0.60
    assert f.riser_cells(fm, g, level, RES) == {(0, 1), (1, 1), (2, 1)}, 'the cell with the 0.60 step; its neighbour is judged again after it'
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None)
    assert biggest_step(g) <= 0.08 + 1e-9, 'at most the ground the model itself had in the first cell (0.08)'
    assert f.riser_cells(fm, g, level, RES) == set()


def test_the_cell_centres_stay_and_the_blocked_row_is_untouched():
    fm = fm_of(rows())
    g, level = grids()
    centre = lambda gg, z: f.terrain.sample(RES, gg, 1, z)
    before = [centre(g, z) for z in (0, 1, 2)]
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None)
    for z, b in zip((0, 1, 2), before):
        assert abs(centre(g, z) - b) <= 0.02, (z, b, centre(g, z))
    assert all(v == 5.30 for row in g[12:] for v in row)
    assert [round(b, 3) for b in before] == [3.625, 3.83, 4.065]


def test_what_is_not_such_a_cell_is_unchanged_to_the_last_digit():
    # a cell with no step over 0.25
    fm = fm_of(rows())
    g, level = grids()
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None)
    assert g[0:4] == [[v] * 12 for v in COLUMN[0:4]], 'cell row 0 has no step'
    # a cell with a 0.30 step whose centre the levelling did not move: the model's own kerb
    g, _ = grids()
    kept = [r[:] for r in g]
    f.straighten_risers(fm, g, kept, RES, log=lambda *_: None)
    assert g == kept
    # a cell in skip, a keep sample
    g, level = grids()
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None, skip={(0, 1), (1, 1), (2, 1)})
    assert g[4:8] == [[v] * 12 for v in COLUMN[4:8]]
    g, level = grids()
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None, keep=lambda i, j: (i, j) == (5, 7))
    assert g[7][5] == 4.39
    # a cell beside a ledge: a ledge row of cells in the map's row 1 keeps what it has
    g, level = grids()
    f.straighten_risers(fm_of(['...', 'LLL', '...', 'XXX']), g, level, RES, log=lambda *_: None)
    assert g[4:8] == [[v] * 12 for v in COLUMN[4:8]]
    # a cell in column 0 of a map with a left connection: the seam's rows are settle_borders'
    g, level = grids()
    f.straighten_risers(fm_of(rows(), [{'direction': 'left'}]), g, level, RES, log=lambda *_: None)
    assert [row[0:4] for row in g[4:8]] == [[v] * 4 for v in COLUMN[4:8]]


def test_the_setup_row_names_the_rule_at_1_3_0():
    import json
    p = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'walked-ground-has-no-fold.json')
    row = json.load(open(p, encoding='utf-8'))
    assert row['at'] == '1.3.0' and 'viridian' in row['areas'] and len(row['areas']) == 26


# viridian-west-seam (GRID-EDGES-1221 open item): the fold lies in the seam cell too (Viridian (0,18) and Route 22 (47,8) hold the same 3.5 to 4.335 step in their shared column;
# the cell centres stand 0.03 apart, so settle_borders sees none). A border cell is straightened: whole when the map beside it is made later, all but the seam samples when it is made.
def west_map():
    return fm_of(rows(), [{'direction': 'left', 'map': 'beside'}])


def test_a_border_cell_whose_neighbour_is_made_later_is_straightened_whole():
    fm = west_map()
    g, level = grids()
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None, made={})
    assert biggest_step(g) <= 0.08 + 1e-9, 'the seam column too: the map beside is levelled to it later'
    assert f.riser_cells(fm, g, level, RES, made={}) == set()


def test_a_border_cell_whose_neighbour_is_made_keeps_the_seam_column_and_the_rest_is_a_ramp():
    fm = west_map()
    g, level = grids()
    # the seam column is a made one: a straight line (the neighbour's own straightening)
    line = [3.57, 3.60, 3.65, 3.73, 3.753, 3.804, 3.859, 3.918, 3.977, 4.035, 4.065, 4.065, 5.30, 5.30, 5.30, 5.30]
    for j in range(16):
        g[j][0] = line[j]
    col0 = [row[0] for row in g]
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None, made={'beside': {}})
    assert [row[0] for row in g] == col0, 'the seam samples are the neighbour\'s: untouched'
    assert max(abs(g[j][1] - g[j][0]) for j in range(12)) <= 0.1, 'and the first column inside meets it with no step'
    assert max(abs(g[j][i] - g[j + 1][i]) for j in range(11) for i in range(1, 12)) <= 0.08 + 1e-9, 'no fold inside the cell'


def test_a_border_cell_is_still_left_alone_when_the_caller_names_no_made_maps():
    fm = west_map()
    g, level = grids()
    before = [r[:] for r in g]
    f.straighten_risers(fm, g, level, RES, log=lambda *_: None)
    assert [r[0:4] for r in g[4:8]] == [r[0:4] for r in before[4:8]]
