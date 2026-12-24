"""The Centers' one rule (owner: "Add PC only"): the nurse behind the counter at the heal spot, a made PC at the counter's east end."""
import anchors
import centre

WALKED = {(x, z) for x in range(2, 14) for z in range(3, 11)} - {(x, z) for x in range(4, 9) for z in range(3, 7)}
NURSE = {"local_id": 1, "at": [7, 2], "graphics": "OBJ_EVENT_GFX_NURSE"}


def zone():
    return {"walked": set(WALKED), "spots": [{"id": "h", "kind": "heal", "cell": (7, 7)}, {"id": "n", "kind": "person", "cell": (7, 5)},
                                              {"id": "o", "kind": "person", "cell": (12, 5)}]}


def test_the_nurse_takes_the_spot_behind_the_counter_at_the_heal_spot_and_the_one_there_takes_hers():
    plan = anchors.Anchored({"npc:1": (12, 5), "npc:2": (7, 5)}, {"npc:1": "o", "npc:2": "n"}, [])
    pc = centre.lay({"npcs": [NURSE]}, zone(), plan)
    assert plan.cells == {"npc:1": (7, 5), "npc:2": (12, 5)} and plan.spot_of == {"npc:1": "n", "npc:2": "o"}
    assert pc == {"cell": (9, 4), "from": (9, 5)}, "the first floor cell east of the counter, used from the one below it"


def test_a_zone_with_no_heal_spot_is_no_center():
    z = zone()
    z["spots"] = z["spots"][1:]
    plan = anchors.Anchored({"npc:1": (12, 5)}, {"npc:1": "o"}, [])
    assert centre.lay({"npcs": [NURSE]}, z, plan) is None and plan.cells == {"npc:1": (12, 5)}
