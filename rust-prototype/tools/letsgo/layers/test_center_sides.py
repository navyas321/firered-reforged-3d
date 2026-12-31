"""BUG-5e1a7c9d: in a Center who stands left of the nurse in FireRed stands left of her, right of her right (VIRIDIAN's gentleman and boy
had changed sides: Let's Go's spots were handed out in the order met)."""
import anchors

OURS = {(x, z) for x in range(1, 17) for z in range(3, 11)} - {(x, 6) for x in range(6, 13)}      # a counter before the nurse
FIRERED = {(x, z) for x in range(0, 15) for z in range(2, 9)} - {(x, 3) for x in range(5, 11)}
NURSE_CELL = (9, 5)


def place(*people):
    npcs = [{"local_id": 1, "at": [7, 2], "graphics": "OBJ_EVENT_GFX_NURSE"}]
    npcs += [{"local_id": n, "at": list(at), "graphics": "OBJ_EVENT_GFX_BOY"} for n, at in enumerate(people, 2)]
    return {"id": "made_center", "indoor": True, "npcs": npcs, "warps": [{"at": [x, 8], "map": "town"} for x in (6, 7, 8)]}


def lay(people, spots):
    zone = {"walked": set(OURS), "spots": [{"id": "heal", "kind": "heal", "cell": (9, 7)}, {"id": "desk", "kind": "person", "cell": NURSE_CELL}]
            + [{"id": "s%d" % n, "kind": "person", "cell": c} for n, c in enumerate(spots)]
            + [{"id": "door", "kind": "warp", "cell": (9, 10), "to": "town"}]}
    return anchors.anchor(place(*people), zone, (7, 8), (9, 10), FIRERED)


def test_viridian_s_three_keep_their_sides():
    got = lay([(12, 5), (4, 7), (2, 3)], [(4, 8), (13, 9), (3, 6)]).cells
    gentleman, boy, youngster = got["npc:2"], got["npc:3"], got["npc:4"]
    assert got["npc:1"] == NURSE_CELL
    assert gentleman[0] > 9 and boy[0] < 9 and youngster[0] < 9, got
    assert not {(9, 6), (9, 7)} & {gentleman, boy, youngster}, "nobody before the nurse"


def test_with_no_spot_on_their_side_they_stand_by_firered_s_place():
    got = lay([(2, 4), (4, 7)], [(13, 5), (14, 8)]).cells
    assert got["npc:2"] == (4, 7) and got["npc:3"] == (6, 10), got


def test_who_is_moved_later_keeps_his_side_too():
    fits = anchors.sided(place((12, 5)), {"npc:1": NURSE_CELL, "npc:2": (13, 9)})
    assert fits("npc:2", (11, 8)) and not fits("npc:2", (8, 9)) and not fits("npc:2", (9, 7)) and fits("npc:1", (2, 2))
