"""CUT comes before SURF: what a cut tree shuts is what it shuts on foot (Vermilion's gym, reached by water round its tree in FireRed, was walked
to in the made town, where the tree stood alone in a way three cells wide)."""
import anchors
import lines
from test_anchors import npc, place, room, zone
from test_lines import wall


def test_a_cut_tree_shuts_on_foot_what_firered_s_shuts_on_foot():
    # FireRed: a wall across row 3 with the tree in its gap at x 3, and water at x 7 that leads round it
    tiles = ["........"] * 3 + ["XXX.XXXW"] + ["........"] * 4
    fr = place(npcs=[npc(1, (6, 1)), npc(2, (3, 3), graphics="OBJ_EVENT_GFX_CUT_TREE")], tiles=tiles)
    made = zone([], walked=wall({3, 4}))
    plan = anchors.Anchored({"npc:1": (6, 1), "npc:2": (3, 3)}, {}, [])
    lines.lay(fr, made, plan, wall({3, 7}), (0, 7), (0, 7))
    trees = {plan.cells["npc:2"], *plan.trees}
    assert len(trees) == 2 and lines._parted(made["walked"], None, trees, (0, 7), {"npc:1": (6, 1)}) == {"npc:1"}, trees
