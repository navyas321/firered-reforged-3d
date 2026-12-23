"""FireRed's ways that have no Let's Go door (R4: each by its kind's rule, none by hand)."""
import anchors
import doors

ROOM = {(x, y) for x in range(12) for y in range(2, 12)}


def place(*warps):
    return {"warps": [{"at": list(at), "map": to} for at, to in warps]}


def plan(cells, unplaced):
    return anchors.Anchored(dict(cells), {}, list(unplaced))


def test_a_second_door_to_one_place_close_by_shares_lets_gos_one():
    p = plan({"warp:1,11": (1, 11)}, ["warp:2,9"])
    made = doors.lay(place(((1, 11), "made_out"), ((2, 9), "made_out")), {"walked": ROOM}, p, {"warp:2,9": []}, {})
    assert made == [] and p.cells["warp:2,9"] == (1, 11) and p.unplaced == []


def test_where_lets_go_has_the_way_from_the_other_side_only_the_door_is_made_where_that_one_puts_one_down():
    p = plan({}, ["warp:5,12"])
    made = doors.lay(place(((5, 12), "made_before")), {"walked": ROOM}, p, {"warp:5,12": [(6, 4)]}, {})
    assert p.cells["warp:5,12"] == (6, 4) and made == [{"cell": (6, 4), "to": "made_before", "event": "warp:5,12"}]


def test_any_other_door_is_made_in_the_wall_where_firereds_stood_from_what_is_anchored():
    """An added place (a lift, a house Let's Go lacks): a made door in the north wall."""
    p = plan({"npc:1": (6, 6)}, ["warp:8,1"])
    fr = place(((8, 1), "made_lift"))
    fr["npcs"] = [{"local_id": 1, "at": [6, 4]}]
    made = doors.lay(fr, {"walked": ROOM}, p, {"warp:8,1": []}, {"npc:1": (6, 4)})
    assert p.cells["warp:8,1"] == (8, 2) and made[0]["cell"] == (8, 2) and p.unplaced == []


def test_a_door_of_firereds_on_a_way_lets_go_leaves_bare_is_given_a_leaf_of_the_other_side_or_the_house_door():
    """FireRed's animated door (behaviour 0x69) at three warps: the first Let's Go way has its own leaf, the second is bare with a leaf on the way
    back, the third is bare on both sides. The fourth warp is a plain mat."""
    at = {(1, 0): "a", (3, 0): "b", (5, 0): "c", (7, 0): "d"}
    fr = {"tiles": ["a" * 9], "behaviors": [0x69, 0, 0, 0x69, 0, 0x69, 0, 0, 0] , "warps": [{"at": [x, 0], "map": to} for (x, _), to in at.items()]}
    fr["behaviors"] = [0x69 if i in (1, 3, 5) else 0 for i in range(9)]
    way = lambda name, x, to, **more: dict(id="%s:door:%s" % (name, to), cells=[[x, 4]], dir="north", to=to, **more)
    zones = {"here": {"doors": [way("here", 1, "a", leaf={"model": "own.gfbmdl"}), way("here", 3, "b"), way("here", 5, "c"), way("here", 7, "d")]},
             "b": {"doors": [way("b", 2, "here", leaf={"model": "back.gfbmdl"})]}, "c": {"doors": [way("c", 2, "here")]}}
    cells = {"warp:%d,0" % x: (x, 4) for x, _ in at}
    assert doors.leaves(fr, "here", zones, cells) == [{"door": "here:door:b", "model": "back.gfbmdl", "event": "warp:3,0"},
                                                      {"door": "here:door:c", "model": "town008_door03.gfbmdl", "event": "warp:5,0"}]
