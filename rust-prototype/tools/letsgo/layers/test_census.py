"""What wave 2's hand rows can be foreseen from: each place's events by kind against the spots its zone holds (made-up places)."""
import census
from test_anchors import npc, place


def test_events_are_counted_by_kind_against_the_zones_holding():
    fr = place(npcs=[npc(1, (1, 1)), npc(2, (2, 1), trainer=True), npc(3, (3, 1), graphics="OBJ_EVENT_GFX_CUT_TREE"), npc(4, (4, 1))], signs=[{"at": [1, 2]}],
               warps=[{"at": [3, 7], "map": "made_town"}, {"at": [4, 7], "map": "made_town"}], coords=[{"at": [2, 4], "type": "trigger"}])
    got = census.count(fr, census.holds("P1 T1 S3 W1"))
    assert got == {"person": (2, 1), "trainer": (1, 1), "sign": (1, 3), "warp": (1, 1), "trigger": (1, 0), "cut_tree": (1, 0)}, "a wide mat is one door"
    assert census.over(got) == {"person": 1, "trigger": 1, "cut_tree": 1}


def test_the_tables_letters_for_trees_and_boulders():
    fr = place(npcs=[npc(1, (1, 1), graphics="OBJ_EVENT_GFX_CUT_TREE"), npc(2, (2, 1), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")])
    assert census.over(census.count(fr, census.holds("C1 B1"))) == {}
    assert census.over(census.count(fr, census.holds("P2 C1"))) == {"boulder": 1}
