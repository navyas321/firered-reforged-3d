"""indigo-floating-steps: a stair or paving piece of a map that lies past its edge over a cell a connected neighbour draws PAVING on goes whatever its height
(no RISE test): the neighbour's paving is the floor there and a tread standing over it floats (Indigo Plateau's south treads over Route 23)."""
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


def test_paved_cells_are_the_cells_an_up_facing_paving_triangle_lies_on():
    path = glb(PAVING, square((1, 1), 4.0))
    assert O.paved_cells([path]) == {(1, 1)}
    assert O.paved_cells([glb(GRASS, square((1, 1), 4.0))]) == set()        # lawn is no paving
    wall = [((0.5, 4.0, 1.5), (0.5, 5.0, 1.5), (0.5, 4.0, 2.5))]            # upright
    assert O.paved_cells([glb(PAVING, wall)]) == set()


def test_paved_levels_put_the_neighbours_paved_cells_in_this_maps_frame_at_minus_infinity():
    mine, maps, heights = maps_and_heights()
    lv = O.paved_levels(mine, maps, {'west': {(3, 1), (2, 2)}})
    assert lv == {(-1, 1): float('-inf'), (-2, 2): float('-inf')}
    assert O.paved_levels(mine, maps, {'west': set()}) == {}


def cut(name, y, cell=(-1, 1)):
    mine, maps, heights = maps_and_heights()
    level_of = O.levels(mine, maps, heights)
    psub = {c: lv for c, lv in O.paved_levels(mine, maps, {'west': {(3, 1)}}).items() if c in level_of}
    path = glb(name, square(cell, y))
    wet_rules.cut_ground(path, psub, which=lambda own: imp.scenery_kinds.kind(own) in ('paving', 'rock'))
    return [t for t in read_tris(path) if t[0] != t[1]]


def test_a_tread_below_the_rise_line_over_a_paved_neighbour_cell_goes_and_a_lawn_stays():
    assert cut(STONE, 4.4) == [], 'a stone tread 0.4 over the neighbour paving: under the 0.6 line, it goes now'
    assert cut(PAVING, 3.9) == []
    assert len(cut(GRASS, 4.4)) == 2, 'lawn is not cut by this rule'
    assert len(cut(STONE, 4.4, cell=(-2, 1))) == 2, 'a cell the neighbour draws no paving on keeps its tread'


def test_the_importer_cuts_paved_cells_in_the_over_neighbour_pass():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'over_neighbour.paved_levels(maps_[m], maps_, paved)' in src and "('paving', 'rock')" in src


def test_the_setup_row_names_the_maps_the_rule_cuts_on_the_shipped_files():
    """THE RULE THAT NAMES THE ROW'S MAPS: a map is named when, in the files 1.3.0 made, it has a stone or paving piece (scenery_kinds 'paving' or 'rock') that lies
    over a cell past its edge on which a CONNECTED neighbour draws paving (over_neighbour.paved_cells, paved_levels, as border_unit cuts them). Read from those files
    (every outdoor map with a connection run through wet_rules.cut_ground on a copy): cerulean, indigo_plateau, route12, route15, route22, route23, route24, route4.
    A player's update makes every map named in a row again, so the row names only these, not the 35 outdoor maps that merely have a connection."""
    import json
    row = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                       'a-stair-over-a-neighbours-paving-past-the-edge-goes.json')
    j = json.load(open(row, encoding='utf-8'))
    w, rows = imp.world(), imp.plan()
    connected = {m for m, v in imp.MAPS.items() if not v.get('released') and m in rows and not any(r['cave'] for r in rows[m])
                 and w[m].get('map_type') != 'MAP_TYPE_UNDERGROUND' and not w[m].get('indoor')
                 and any(c['map'] in rows and not any(r['cave'] for r in rows[c['map']]) for c in w[m].get('connections') or ())}
    assert j['at'] == '1.3.1'
    assert j['areas'] == ['cerulean', 'indigo_plateau', 'route12', 'route15', 'route22', 'route23', 'route24', 'route4']
    assert set(j['areas']) <= connected, 'every named map is one the border pass reaches'
