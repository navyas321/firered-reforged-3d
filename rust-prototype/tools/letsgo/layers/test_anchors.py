"""The anchors on made-up places: a FireRed place in world.json's shape and a zone of spots. No game data."""
import anchors


def npc(local_id, at, trainer=False, graphics="OBJ_EVENT_GFX_BOY"):
    return {"local_id": local_id, "at": list(at), "graphics": graphics, "trainer_type": "TRAINER_TYPE_NORMAL" if trainer else "TRAINER_TYPE_NONE", "script": "S%d" % local_id}


def place(**more):
    base = {"id": "made_route", "npcs": [], "signs": [], "hidden_items": [], "coords": [], "warps": []}
    base.update(more)
    return base


def room(width=8, height=8):
    return {(x, y) for x in range(width) for y in range(height)}


def zone(spots, walked=None, **more):
    base = {"id": "made001", "walked": walked if walked is not None else room(), "spots": spots}
    base.update(more)
    return base


def spot(sid, kind, at, **more):
    base = {"id": sid, "kind": kind, "cell": list(at)}
    base.update(more)
    return base


def test_the_events_of_a_place_by_kind():
    fr = place(
        npcs=[npc(1, (1, 1)), npc(2, (2, 1), trainer=True), npc(3, (3, 1), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(4, (4, 1), graphics="OBJ_EVENT_GFX_CUT_TREE"),
              npc(5, (5, 1), graphics="OBJ_EVENT_GFX_PUSHABLE_BOULDER")],
        signs=[{"at": [1, 2]}], hidden_items=[{"at": [2, 2]}], coords=[{"at": [3, 2], "type": "trigger"}, {"at": [3, 2], "type": "trigger"}], warps=[{"at": [4, 2], "map": "made_house"}])
    got = [(e["id"], e["kind"]) for e in anchors.events(fr)]
    assert got == [("npc:1", "person"), ("npc:2", "trainer"), ("npc:3", "item"), ("npc:4", "cut_tree"), ("npc:5", "boulder"), ("sign:1,2", "sign"), ("hidden:2,2", "item"),
                   ("trigger:3,2", "trigger"), ("warp:4,2", "warp")]


def test_trainers_take_the_trainer_spots_in_the_order_met_walking_from_the_entrance():
    # The entrance is at the south (the bottom row): the FireRed trainer met first is the southern one, whatever its number.
    fr = place(npcs=[npc(1, (3, 1), trainer=True), npc(2, (3, 6), trainer=True)])
    z = zone([spot("15:0", "trainer", (2, 0)), spot("15:1", "trainer", (2, 5))])
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(2, 7), fr_walked=room())
    assert made.cells == {"npc:2": (2, 5), "npc:1": (2, 0)}
    assert made.spot_of == {"npc:2": "15:1", "npc:1": "15:0"}
    assert made.unplaced == []


def test_a_door_takes_the_door_to_the_same_place_and_a_wide_mat_is_one_door():
    fr = place(warps=[{"at": [3, 7], "map": "made_town"}, {"at": [4, 7], "map": "made_town"}, {"at": [6, 0], "map": "made_upstairs"}])
    z = zone([spot("4:0", "warp", (1, 0), to="made002"), spot("4:1", "warp", (5, 7), to="made003")])
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(5, 7), fr_walked=room(), alias={"made_town": "made003", "made_upstairs": "made002"})
    assert made.cells == {"warp:3,7": (5, 7), "warp:4,7": (5, 7), "warp:6,0": (1, 0)}


def test_what_has_no_spot_of_its_kind_stands_by_the_same_landmark():
    fr = place(npcs=[npc(1, (2, 2)), npc(2, (3, 2))])
    z = zone([spot("1:0", "person", (5, 5))])
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room())
    assert made.cells["npc:1"] == (5, 5)
    assert made.cells["npc:2"] == (6, 5), "one east of the person it stood one east of"
    assert "npc:2" not in made.spot_of and made.unplaced == []


def test_a_hand_row_goes_before_the_rule_and_its_spot_is_taken():
    fr = place(npcs=[npc(1, (2, 6)), npc(2, (2, 1))])
    z = zone([spot("1:0", "person", (5, 6)), spot("1:1", "person", (5, 1))])
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room(), rows=[{"event": "npc:1", "spot": "1:1"}])
    assert made.cells == {"npc:1": (5, 1), "npc:2": (5, 6)}
    made = anchors.anchor(fr, z, fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room(), rows=[{"event": "npc:1", "cell": [0, 0]}])
    assert made.cells == {"npc:1": (0, 0), "npc:2": (5, 6)}


def test_with_no_landmark_an_event_is_left_for_a_hand_row():
    fr = place(npcs=[npc(1, (2, 2))])
    made = anchors.anchor(fr, zone([]), fr_entrance=(2, 7), zone_entrance=(5, 7), fr_walked=room())
    assert made.cells == {} and made.unplaced == ["npc:1"]


def test_a_ledge_is_walked_one_way():
    walked = {(0, 0), (0, 2), (0, 3)}
    ledges = {(0, 1): (0, 1)}
    assert anchors.distances(walked, (0, 0), ledges)[(0, 3)] == 2
    assert (0, 0) not in anchors.distances(walked, (0, 3), ledges)


def test_a_row_may_lay_an_event_beside_another_wherever_that_one_stands():
    """A thing on a table (the lab's three balls): no spot, not walked; a row says how it stands to the person beside it."""
    fr = place(npcs=[npc(1, (3, 3)), npc(2, (5, 1), graphics="OBJ_EVENT_GFX_ITEM_BALL"), npc(3, (6, 1), graphics="OBJ_EVENT_GFX_ITEM_BALL")])
    z = zone([spot("1:0", "person", (2, 5))])
    rows = [{"event": "npc:2", "by": "npc:1", "offset": [2, -2]}, {"event": "npc:3", "by": "npc:1", "offset": [3, -2]}, {"walk": "Made_Movement", "actor": 1, "start": [1, 1]}]
    made = anchors.anchor(fr, z, fr_entrance=(3, 7), zone_entrance=(2, 7), fr_walked=room(), rows=rows)
    assert made.cells == {"npc:1": (2, 5), "npc:2": (4, 3), "npc:3": (5, 3)}


def test_a_mat_cell_cornering_the_mat_is_of_the_same_door():
    """Wave 0's real home: the mat's third cell touches it only at a corner, and was left with no cell."""
    fr = place(warps=[{"at": [4, 6], "map": "made_town"}, {"at": [5, 6], "map": "made_town"}, {"at": [3, 7], "map": "made_town"}])
    z = zone([spot("d", "warp", (2, 7), to="made002")])
    made = anchors.anchor(fr, z, fr_entrance=(4, 6), zone_entrance=(2, 7), fr_walked=room(), alias={"made_town": "made002"})
    assert made.cells == {"warp:4,6": (2, 7), "warp:5,6": (2, 7), "warp:3,7": (2, 7)} and made.unplaced == []


def test_two_spots_on_one_cell_take_one_thing():
    """Wave 2's real towns: two of Let's Go's people stand on one cell (two times of the game)."""
    fr = place(npcs=[npc(1, (1, 1)), npc(2, (3, 3))])
    z = zone([spot("a", "person", (2, 2)), spot("b", "person", (2, 2))])
    got = anchors.anchor(fr, z, (0, 7), (0, 7), room())
    assert len({got.cells["npc:1"], got.cells["npc:2"]}) == 2


def test_several_doors_to_one_neighbour_are_paired_by_where_they_stand():
    """Wave 2's real Mt. Moon B2F: three ladders to the floor above; walking order swapped two of them."""
    ups = [{"at": [2, 1], "map": "made_up"}, {"at": [9, 1], "map": "made_up"}, {"at": [5, 9], "map": "made_up"}]
    fr = place(warps=ups)
    spots = [spot(n, "warp", (u["at"][0] + 5, u["at"][1] + 8), to="up") for n, u in zip("abc", ups)]
    walked = {(x + 5, y + 8) for x, y in room(12, 12)}
    for order in (spots, spots[::-1]):
        got = anchors.anchor(fr, zone(order, walked=walked), (11, 9), (13, 18), room(12, 12), alias={"made_up": "up"})
        assert got.spot_of == {"warp:2,1": "a", "warp:9,1": "b", "warp:5,9": "c"}


def test_a_way_firered_shuts_on_one_side_of_a_cell_is_not_walked_through():
    """Behaviours 48-55: a one-way wall on a cell's edge (Mt. Moon B2F's floor is three pieces by them)."""
    ledges = anchors.Ledges()
    ledges.walls = {((x, 3), (0, -1)) for x in range(8)}
    far = anchors.distances(room(), (2, 7), ledges)
    assert (2, 3) in far and (2, 2) not in far, "north of row 3 is shut"
    assert (7, 3) in anchors.distances(room(), (7, 7), ledges) and (7, 2) not in anchors.distances(room(), (7, 7), ledges)
    assert (2, 3) not in anchors.distances(room(), (2, 0), ledges), "and shut from the other side"


def test_one_comes_in_by_the_door_that_stands_where_firereds_did():
    """Mt. Moon B2F again: the entrance was taken as the first door to the floor above, not the one come in by."""
    ups = [{"at": [2, 1], "map": "made_up"}, {"at": [9, 1], "map": "made_up"}]
    z = zone([spot("a", "warp", (14, 9), to="up"), spot("b", "warp", (7, 9), to="up")])
    fr = place(warps=ups)
    assert anchors.door_of(fr, z, (2, 1), "made_up", {"made_up": ["up"]}) == (7, 9)
    assert anchors.door_of(fr, z, (9, 1), "made_up", {"made_up": ["up"]}) == (14, 9)
    assert anchors.door_of(fr, z, (5, 5), "made_up", {"made_up": ["up"]}) is None


def test_a_spot_nobody_can_stand_beside_is_never_taken():
    """Wave 3's real Cerulean Cave: Let's Go keeps rows off the floor; FireRed's people were laid there and unreachable."""
    fr = place(npcs=[npc(1, (1, 1))])
    z = zone([spot("off", "person", (20, 20))])
    got = anchors.anchor(fr, z, (0, 7), (0, 7), room())
    assert got.spot_of == {} and got.cells.get("npc:1") != (20, 20)


def test_upstairs_of_a_center_is_no_way_and_a_warp_on_a_plain_tile_is_only_arrived_at():
    """The owner left the 19 upper floors out; FireRed takes a player only from a warp tile (lib.rs warp_tile)."""
    tiles, behaviors = ["a" * 8] * 8, [0] * 64
    behaviors[8 * 1 + 1] = 0x62
    fr = place(tiles=tiles, behaviors=behaviors, warps=[{"at": [1, 1], "map": "made_up"}, {"at": [1, 2], "map": "made_up"},
                                                        {"at": [6, 6], "map": "made_up"}, {"at": [3, 3], "map": "made_center_2f"}])
    got = {e["id"]: e.get("arrival", False) for e in anchors.events(fr)}
    assert got == {"warp:1,1": False, "warp:1,2": False, "warp:6,6": True}, "the mat's second cell is the door's; the far plain one is arrived at"
    laid = anchors.anchor(dict(fr, npcs=[npc(1, (5, 6))]), zone([spot("p", "person", (5, 6))]), (0, 7), (0, 7), room())
    assert laid.cells["warp:6,6"] != laid.cells["npc:1"] and "warp:6,6" not in laid.unplaced
