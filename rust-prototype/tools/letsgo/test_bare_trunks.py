"""forest-crownless (BUG-36ea3b24): a tall trunk that ends bare over cells FireRed blocks is taken out whole and its cells are tree cells for the fill; a crowned one,
a short one and one over a cell one walks on are left; the map's tree count never falls. Made-up trees."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_area_rules import made_map  # noqa: E402


def trunk(top, x=0.0, z=0.0, w=0.2):
    """A trunk: a tube of four upright sides of width w, rings every tile up to `top`, centred on (x, z)."""
    tris = []
    h = w / 2
    corners = [(x - h, z - h), (x + h, z - h), (x + h, z + h), (x - h, z + h)]
    y = 0.0
    while y < top - 1e-9:
        y1 = min(y + 1.0, top)
        for (ax, az), (bx, bz) in zip(corners, corners[1:] + corners[:1]):
            tris += [((ax, y, az), (bx, y, bz), (bx, y1, bz)), ((ax, y, az), (bx, y1, bz), (ax, y1, az))]
        y = y1
    return dict(kind='tree', key=('trunk', x, z), centre=(x, z), bbox=(x - h, x + h, z - h, z + h), low=0.0, path='', tris=[('shadowtable02_t|wood01_forest', t) for t in tris])


def crown(lo, hi, x=0.0, z=0.0):
    tris = [((x - 1, lo, z), (x + 1, lo, z), (x, hi, z + 0.5)), ((x - 1, hi, z), (x + 1, hi, z), (x, lo, z + 0.5))]
    return dict(kind='tree', key=('crown', x, z), centre=(x, z), bbox=(x - 1, x + 1, z - 1, z + 1), low=lo, path='', tris=[('shadowtable01_t3|leaf02_forest', t) for t in tris])


def tree(*parts):
    return dict(kind='tree', parts=list(parts), centre=parts[0]['centre'])


GROUND = lambda x, z: 0.0  # noqa: E731


def forest(rows):
    fm = made_map(rows, tree_metatiles=[5])
    fm['cells'] = [5 if ch == 'X' else 0 for row in rows for ch in row]
    return fm


def test_a_tall_trunk_that_ends_bare_over_a_blocked_cell_gives_its_cell():
    fm = forest(['...', '.X.', '...'])
    assert area_rules.bare_trunk(tree(trunk(9.0, 1.0, 1.0)), fm, GROUND) == {(1, 1)}


def test_a_trunk_with_a_leaf_card_at_its_top_stays():
    fm = forest(['...', '.X.', '...'])
    assert area_rules.bare_trunk(tree(trunk(9.0, 1.0, 1.0), crown(4.0, 5.5, 1.0, 1.0)), fm, GROUND) is None



def test_a_trunk_that_is_not_tall_is_left_alone():
    fm = forest(['...', '.X.', '...'])
    assert area_rules.bare_trunk(tree(trunk(5.0, 1.0, 1.0)), fm, GROUND) is None


def test_a_trunk_over_a_cell_one_walks_on_is_not_touched_by_this_rule():
    fm = forest(['...', '...', '...'])
    assert area_rules.bare_trunk(tree(trunk(9.0, 1.0, 1.0)), fm, GROUND) is None
    beside = forest(['.X.', '...', '...'])      # a thick trunk whose box reaches a walked cell by a quarter of it
    assert area_rules.bare_trunk(tree(trunk(9.0, 1.0, 0.7, w=1.0)), beside, GROUND) is None


def test_a_thick_trunk_that_fills_more_than_its_cell_gives_all_its_cells_back():
    fm = forest(['...', '.XX', '.XX'])
    assert area_rules.bare_trunk(tree(trunk(9.0, 1.5, 1.5, w=1.3)), fm, GROUND) == {(1, 1), (2, 1), (1, 2), (2, 2)}


def test_the_cells_come_back_as_tree_cells_and_the_fill_plants_a_tree_on_each_so_the_count_never_falls():
    # the trunk stands on a cell FireRed gives no tree tile (forced_tree_cells makes it a tree cell); the map's own tree is planted there
    fm = forest(['...', '.#.', '...'])
    fm['tiles'] = ['...', '.X.', '...']
    cells = area_rules.bare_trunk(tree(trunk(9.0, 1.0, 1.0)), fm, GROUND)
    assert cells == {(1, 1)} and area_rules.fill_kind(fm, 1, 1) == 'rock'
    forced = dict(fm, forced_tree_cells=cells)
    assert area_rules.fill_kind(forced, 1, 1) == 'tree'
    donor = dict(kind='tree', parts=[dict(kind='tree', key=(0, 1), centre=(6, 6), bbox=(5, 7, 5, 7), low=0.0, path='',
                                          tris=[('x', ((5.8, 0.0, 5.8), (6.2, 1.0, 6.0), (6.0, 1.0, 6.2)))])], centre=(6, 6))
    out = area_rules.fill(forced, [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]][:3], [('own', [donor])], [], GROUND)
    planted = [f for f in out if f['cell'] == [1, 1]]
    assert planted and planted[0]['kind'] == 'tree' and planted[0].get('source') and not planted[0].get('dropped'), out
