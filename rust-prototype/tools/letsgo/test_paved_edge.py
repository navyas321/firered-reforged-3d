"""indigo-floating-steps: a stair, paving or stone piece of a map that lies past its edge over a cell a neighbour draws itself (a cell one walks on, or a blocked cell
its height file covers) goes whatever its height (no RISE test) and whatever that cell wears: the neighbour's own ground is the floor there and a tread standing over it
floats (Indigo Plateau's south treads over Route 23; Saffron Connection's step group over Route 5's lawn)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import over_neighbour as O  # noqa: E402
import wet_rules  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
from test_over_neighbour import glb, maps_and_heights, square  # noqa: E402
from test_cut_over_cells import read_tris  # noqa: E402

PAVING = 'tile01_03_area03'
STONE = 'stone01_area01'
GRASS = 'greenblend01_com'


def test_drawn_levels_put_every_cell_the_neighbour_draws_at_minus_infinity():
    mine, maps, heights = maps_and_heights()
    level_of = O.levels(mine, maps, heights)
    assert level_of
    assert O.drawn_levels(level_of) == {c: float('-inf') for c in level_of}
    assert O.drawn_levels({}) == {}


def cut(name, y, cell=(-1, 1)):
    mine, maps, heights = maps_and_heights()
    level_of = O.levels(mine, maps, heights)
    psub = O.drawn_levels(level_of)
    path = glb(name, square(cell, y))
    wet_rules.cut_ground(path, psub, which=lambda own: imp.scenery_kinds.kind(own) in ('paving', 'rock'))
    return [t for t in read_tris(path) if t[0] != t[1]]


def test_a_tread_under_the_rise_line_over_a_cell_the_neighbour_draws_goes_and_a_lawn_stays():
    assert cut(STONE, 4.4) == [], 'a stone tread 0.4 over the neighbour: under the 0.6 line, it goes now'
    assert cut(PAVING, 3.9) == []
    assert len(cut(GRASS, 4.4)) == 2, 'lawn is not cut by this rule'


def test_a_step_over_the_neighbours_lawn_goes_too():
    """Saffron Connection's step group (paving material, 2.7 to 6.4 high) stood over Route 5's lawn: the cell wears lawn, not paving, and the piece went on standing."""
    assert cut(PAVING, 4.4) == [], 'a paving step over a lawn cell of the neighbour'
    assert cut(PAVING, 9.0) == [], 'and one far above it'


def test_the_importer_cuts_the_cells_a_neighbour_draws_in_the_over_neighbour_pass():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'over_neighbour.drawn_levels(level_of)' in src and "('paving', 'rock')" in src


def test_the_setup_row_names_the_maps_the_rule_cuts_on_the_shipped_files():
    """THE RULE THAT NAMES THE ROW'S MAPS: a map is named when, in the files 1.3.0 made, it has a stone or paving piece (scenery_kinds 'paving' or 'rock') that lies
    over a cell past its edge that a neighbour draws itself (over_neighbour.levels, drawn_levels, as border_unit cuts them). Read from those files
    (every outdoor map with a connection run through wet_rules.cut_ground on a copy): cerulean, cinnabar_island, indigo_plateau, lavender, pewter, route11, route12, route13, route15, route21_north, route21_south, route22, route23, route24, route3, route4, route6, route7, route9, saffron_connection, vermilion, viridian.
    A player's update makes every map named in a row again, so the row names only these, not every outdoor map that merely has a connection."""
    import json
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'a-stair-over-a-neighbours-paving-past-the-edge-goes.json')
    j = json.load(open(row, encoding='utf-8'))
    w, rows = imp.world(), imp.plan()
    connected = {m for m, v in imp.MAPS.items() if not v.get('released') and m in rows and not any(r['cave'] for r in rows[m])
                 and w[m].get('map_type') != 'MAP_TYPE_UNDERGROUND' and not w[m].get('indoor')
                 and any(c['map'] in rows and not any(r['cave'] for r in rows[c['map']]) for c in w[m].get('connections') or ())}
    assert j['at'] == '1.3.2'
    assert j['areas'] == ['cerulean', 'cinnabar_island', 'indigo_plateau', 'lavender', 'pewter', 'route11', 'route12', 'route13', 'route15', 'route21_north', 'route21_south', 'route22', 'route23', 'route24', 'route3', 'route4', 'route6', 'route7', 'route9', 'saffron_connection', 'vermilion', 'viridian']
    assert set(j['areas']) <= connected, 'every named map is one the border pass reaches'
