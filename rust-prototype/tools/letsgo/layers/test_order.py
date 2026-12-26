"""Trainers along one way stand in FireRed's order along it, on Let's Go's own spots (anchors.in_line)."""
import json
import os

import pytest

import anchors
import checks
import zone_form

MADE = os.environ.get("FIRERED_MADE_WORLD")

# Nugget Bridge: FireRed's six cells, and Let's Go's spots for them.
THEIRS = [(12, 19), (10, 22), (12, 25), (10, 28), (12, 31), (5, 21)]
OURS = [(13, 20), (10, 24), (13, 28), (10, 32), (13, 36), (5, 22)]


def test_the_bridge_s_trainers_take_the_spots_in_fire_red_s_order():
    events = [{"id": "npc:%d" % (i + 2), "kind": "trainer", "at": at} for i, at in enumerate(THEIRS)]
    spots = {"s%d" % i: {"id": "s%d" % i, "kind": "trainer", "cell": c} for i, c in enumerate(OURS)}
    backwards = ["s4", "s2", "s1", "s0", "s5", "s3"]      # as met from the far end
    spot_of = {e["id"]: s for e, s in zip(events, backwards)}
    cells = {i: spots[s]["cell"] for i, s in spot_of.items()}
    anchors.in_line(events, cells, spot_of, spots, set(cells.values()))
    assert [cells[e["id"]] for e in events] == OURS
    assert [spot_of[e["id"]] for e in events] == ["s%d" % i for i in range(6)]


def test_a_run_in_order_and_two_trainers_are_left_alone():
    events = [{"id": "a", "kind": "trainer", "at": (1, 1)}, {"id": "b", "kind": "trainer", "at": (1, 4)}]
    spots = {"s": {"id": "s", "kind": "trainer", "cell": (1, 9)}, "t": {"id": "t", "kind": "trainer", "cell": (1, 2)}}
    cells, spot_of = {"a": (1, 9), "b": (1, 2)}, {"a": "s", "b": "t"}
    anchors.in_line(events, cells, spot_of, spots, set(cells.values()))
    assert cells == {"a": (1, 9), "b": (1, 2)}


@pytest.mark.skipif(not MADE, reason="FIRERED_MADE_WORLD names no made world")
def test_no_made_way_has_its_trainers_in_an_order_the_rule_would_set_right():
    data = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "data")
    with open(os.path.join(data, "world.json"), encoding="utf-8") as f:
        maps = {m["id"]: m for m in json.load(f)["maps"]}
    bad = []
    for name in sorted(os.listdir(os.path.join(MADE, "layers"))):
        with open(os.path.join(MADE, "layers", name), encoding="utf-8") as f:
            top = json.load(f)
        with open(os.path.join(MADE, "zones", name), encoding="utf-8") as f:
            spots = {s["id"]: dict(s, cell=tuple(s["cell"])) for s in json.load(f).get("spots", [])}
        for layer in [top] + top.get("also", []):
            if layer["firered"] not in maps:
                continue
            cells = {i: tuple(c) for i, c in layer["cells"].items()}
            was = dict(cells)
            anchors.in_line(anchors.events(maps[layer["firered"]]), cells, dict(layer.get("spots", {})), spots, set(cells.values()))
            if cells != was:
                bad.append("%s %s: %s" % (layer["firered"], name, sorted(i for i in cells if cells[i] != was[i])))
    assert not bad, "%d ways: %s" % (len(bad), bad)


def test_a_sight_fire_red_stops_at_a_wall_reaches_the_made_wall_one_cell_farther():
    place = {"npcs": [{"local_id": 2, "at": [3, 0], "movement": "MOVEMENT_TYPE_FACE_LEFT", "trainer_sight": "2"}]}
    zone = {"walked": {(x, 0) for x in range(1, 5)}, "spots": []}
    theirs = {(x, 0) for x in range(1, 4)}      # three wide: two cells before him, then the wall
    assert checks.reach(place, zone, {"npc:2": (4, 0)}, {}, {}, theirs) == {"npc:2": 3}
    assert checks.reach(place, zone, {"npc:2": (4, 0)}, {}, {}, theirs | {(0, 0)}) == {}, "FireRed's own way goes on past his sight"
    assert checks.reach(place, dict(zone, walked=zone["walked"] | {(0, 0)}), {"npc:2": (4, 0)}, {}, {}, theirs) == {}, "a wide place, no rail"


def test_on_a_way_that_bends_with_one_spot_the_order_is_counted_along_the_walk():
    events = [{"id": i, "kind": "trainer", "at": at} for i, at in (("a", (1, 4)), ("b", (3, 4)), ("c", (5, 3)))]
    here = anchors.distances({(x, 4) for x in range(1, 6)} | {(5, 3)}, (1, 4))      # met a, b, c
    ground = {(x, 0) for x in range(6)} | {(5, 1), (5, 2)}
    there = anchors.distances(ground, (5, 2))      # entered at the other end
    cells = {"a": (3, 0), "b": (5, 1), "c": (0, 0)}
    spot_of = {"b": "s"}
    anchors.along(events, cells, spot_of, here, there)
    assert cells == {"a": (5, 1), "b": (3, 0), "c": (0, 0)}, "met in FireRed's order from where he enters"
    assert spot_of == {"a": "s"}, "the spot goes with its cell"
    assert sorted(cells.values()) == [(0, 0), (3, 0), (5, 1)]

def test_the_walk_s_order_does_not_undo_the_order_the_spots_were_given():
    """Route 19: the four on Let's Go's spots stood in FireRed's order; dealt again with the two who hold none, they ran backwards."""
    events = [{"id": i, "kind": "trainer", "at": at} for i, at in (("a", (1, 1)), ("b", (1, 4)), ("c", (1, 7)), ("d", (2, 8)))]
    here = anchors.distances({(1, y) for y in range(1, 9)} | {(2, 8)}, (1, 1))      # met a, b, c, d
    there = anchors.distances({(0, y) for y in range(10)}, (0, 9))      # entered at the far end
    cells = {"a": (0, 1), "b": (0, 3), "c": (0, 5), "d": (0, 0)}      # d holds no spot and stands out of order
    spot_of = {"a": "s", "b": "t", "c": "u"}
    anchors.along(events, cells, spot_of, here, there)
    assert cells == {"a": (0, 1), "b": (0, 3), "c": (0, 5), "d": (0, 0)}
    assert spot_of == {"a": "s", "b": "t", "c": "u"}


def test_a_floor_of_arrows_has_no_way_to_order_its_trainers_along(monkeypatch):
    """Viridian Gym: one is carried about it, nobody walks it in a line, and a trainer dealt another cell stands on a lane."""
    called = []
    monkeypatch.setattr(anchors, "in_line", lambda *a: called.append("in_line"))
    monkeypatch.setattr(anchors, "along", lambda *a: called.append("along"))
    place = {"id": "made_gym", "npcs": [{"local_id": 1, "at": [1, 1], "trainer_type": "TRAINER_TYPE_NORMAL", "graphics": "OBJ_EVENT_GFX_BOY", "script": "S"}]}
    floor = {(x, y) for x in range(4) for y in range(4)}
    arrows = anchors.Ledges()
    arrows.movers = {(2, 2): ((0, 1), "arrow")}
    for ledges, want in ((anchors.Ledges(), ["in_line", "along"]), (arrows, [])):
        del called[:]
        anchors.anchor(place, {"walked": floor, "spots": [], "ledges": ledges}, (0, 0), (0, 0), floor)
        assert called == want
