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
