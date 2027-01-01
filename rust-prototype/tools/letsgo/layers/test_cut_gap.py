"""BUG-5e1a7c96: a CUT tree stood under Let's Go's ledge in VIRIDIAN: cut down, its own cell was walked and the next was a bank, where
FireRed walks through. A cut tree or a smash rock stands where the two sides of it that FireRed walks are walked in ours too, in a
narrow way of ours where one is near."""
import anchors
from test_anchors import npc, place

# row 3 is the bank ('#': not walked), open at x 6 (one cell) and at the east end; FireRed's tree has ground north and south of it
GRID = ["##########",
        "#.........",
        "#.........",
        "######.#..",
        "#.........",
        "#.........",
        "##########"]
WALKED = {(x, y) for y, row in enumerate(GRID) for x, c in enumerate(row) if c == "."}


def moved(look, at):
    thing = dict(npc(1, (3, 3)), graphics=look)
    solid = [1 << 10 if i in (3 * 8 + 2, 3 * 8 + 4) else 0 for i in range(56)]      # FireRed's: walls west and east of it
    fr = dict(place(npcs=[thing], tiles=[[0] * 8] * 7), cells=solid)
    cells = {"npc:1": at}
    anchors.workable(fr, cells, WALKED, (1, 5), (), ())
    return cells["npc:1"]


def test_a_cut_tree_under_a_bank_goes_to_the_way_through_it():
    for look in ("OBJ_EVENT_GFX_CUT_TREE", "OBJ_EVENT_GFX_ROCK_SMASH_ROCK"):
        assert moved(look, (3, 4)) == (6, 3), "walked north and south, and it shuts a way of one cell"


def test_one_with_both_sides_walked_stays():
    assert moved("OBJ_EVENT_GFX_CUT_TREE", (6, 3)) == (6, 3)
    assert moved("OBJ_EVENT_GFX_CUT_TREE", (3, 2)) != (3, 2), "a bank south of it is the same fault"


def test_one_moved_off_a_bank_has_ground_two_cells_each_side():
    x, y = moved("OBJ_EVENT_GFX_CUT_TREE", (3, 2))
    assert {(x, y + d) for d in (-2, -1, 0, 1, 2)} <= WALKED or (x, y) == (6, 3), "one cell off the bank is the bank two steps on"
