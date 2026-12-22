"""borrowed-furn-b (12-21, owner: nothing of FireRed's furniture is left out, and no room draws another room's): a room whose own model has no part of a kind (the Marts'
drinks fridge and poster, the Gyms' picture, the Trainer Tower's pillars, the Mansion's vents, the One Island Center's cable) is not given another room's piece: the rooms table's
`made_by_rule` rows have it made on FireRed's cells, in FireRed's tile colour. Run: python -m pytest tools/letsgo/test_room_borrowed_made.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import game_data  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(HERE))
MAKERS = {"fridge": "fridge_piece", "panel": "panel_piece", "pillar": "pillar_piece", "vent": "vent_piece", "cable": "cable_piece"}


def table():
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        return json.load(f)


def _box(path):
    lo, hi = rooms.glb_box(path)
    return lo, hi


def test_the_kinds_are_named_for_their_makers():
    assert rooms.made_how_for("drinks fridge") == "fridge"
    assert rooms.made_how_for("poster") == "panel" and rooms.made_how_for("picture") == "panel"
    assert rooms.made_how_for("pillar") == "pillar" and rooms.made_how_for("lamp post") == "pillar"
    assert rooms.made_how_for("vent") == "vent" and rooms.made_how_for("cable") == "cable"
    assert rooms.made_how_for("record machine") == "machine" and rooms.made_how_for("quiz machine") == "machine"
    for how in MAKERS:
        assert how in rooms.COLOURED, "each takes FireRed's tile colour (the owner's pick, 16:29)"


def test_a_floor_piece_stands_on_its_cells_and_a_wall_piece_hangs_on_the_back_of_them(tmp_path):
    for how, high in (("fridge", (1.4, 2.0)), ("pillar", (2.7, 2.9)), ("cable", (0.1, 0.4))):
        for w, d in ((1.0, 1.0), (2.0, 1.0), (1.0, 2.0)):
            out = str(tmp_path / f"{how}_{w}_{d}.glb")
            getattr(rooms, MAKERS[how])(out, w, d)
            lo, hi = _box(out)
            assert hi[0] - lo[0] <= w + 1e-6 and hi[2] - lo[2] <= d + 1e-6, (how, w, d)
            assert abs(lo[1]) < 1e-6 and high[0] < hi[1] < high[1], (how, hi[1])
    for how, (y0, y1) in (("panel", (0.9, 1.9)), ("vent", (1.8, 2.5))):
        for w, d in ((1.0, 1.0), (2.0, 1.0)):
            out = str(tmp_path / f"{how}_{w}_{d}.glb")
            getattr(rooms, MAKERS[how])(out, w, d)
            lo, hi = _box(out)
            assert hi[0] - lo[0] <= w + 1e-6 and y0 <= lo[1] and hi[1] <= y1, (how, lo, hi)
            assert hi[2] - lo[2] < 0.2, "a wall piece is flat against the wall"


def test_a_made_piece_wears_the_tile_colour_it_is_given(tmp_path):
    for how, name in MAKERS.items():
        a, b = str(tmp_path / (how + "_a.glb")), str(tmp_path / (how + "_b.glb"))
        getattr(rooms, name)(a, 1.0, 1.0)
        getattr(rooms, name)(b, 1.0, 1.0, colour=(0.2, 0.4, 0.1))
        assert open(a, "rb").read() != open(b, "rb").read(), how


def test_the_table_makes_the_pieces_the_models_have_no_part_for_and_only_those():
    t = table()
    for room in ("VermilionCity_Mart", "SixIsland_Mart"):
        assert rooms.made_how(t, room, "drinks fridge") == "fridge" and rooms.made_how(t, room, "poster") == "panel"
    assert rooms.made_how(t, "TrainerTower_5F", "pillar") == "pillar"
    assert rooms.made_how(t, "PokemonMansion_2F", "vent") == "vent"
    assert rooms.made_how(t, "FuchsiaCity_Gym", "picture") == "panel"
    assert rooms.made_how(t, "OneIsland_PokemonCenter_1F", "cable") == "cable", "FireRed draws the cable there: it is made, not left out"
    assert rooms.made_how(t, "PokemonMansion_2F", "drinks fridge") is None
    counts = {}
    for r in t["made_by_rule"]:
        counts[r["kind"]] = counts.get(r["kind"], 0) + 1
    assert counts["drinks fridge"] == 9 and counts["poster"] == 9 and counts["pillar"] == 8 and counts["vent"] == 5 and counts["picture"] == 3


def test_an_escalator_is_a_belt_of_treads_that_reaches_what_it_leads_to(tmp_path):
    assert rooms.made_how_for("escalator up") == "escalator_up" and rooms.made_how_for("escalator down") == "escalator_down"
    assert "escalator_up" in rooms.COLOURED and "escalator_down" in rooms.COLOURED
    for w, d in ((1.0, 2.0), (1.0, 3.0)):
        up, down = str(tmp_path / f"up{d}.glb"), str(tmp_path / f"down{d}.glb")
        rooms.escalator_up_piece(up, w, d)
        rooms.escalator_down_piece(down, w, d)
        lo, hi = _box(up)
        assert abs(lo[1]) < 1e-6 and hi[1] >= 0.9 * 2.8, "a way up reaches the height it leads to (room_cover REACH)"
        assert hi[0] - lo[0] <= w + 1e-6 and hi[2] - lo[2] <= d + 1e-6
        lo, hi = _box(down)
        assert lo[1] <= -0.9 * 2.8 and 0.5 < hi[1] < 1.2, "a way down sinks from the floor, its rails standing over it"


def test_the_table_makes_every_centers_escalators_and_none_is_borrowed():
    t = table()
    ups = [r for r in t["made_by_rule"] if r["kind"] == "escalator up"]
    downs = [r for r in t["made_by_rule"] if r["kind"] == "escalator down"]
    assert len(ups) == 16 and len(downs) == 19 and all(r["how"] == "escalator_up" for r in ups) and all(r["how"] == "escalator_down" for r in downs)
    assert rooms.made_how(t, "ViridianCity_PokemonCenter_2F", "escalator down") == "escalator_down"
    assert rooms.made_how(t, "VermilionCity_PokemonCenter_1F", "escalator up") == "escalator_up"


def _treads(maker, w, d, monkeypatch):
    seen = {}
    monkeypatch.setattr(rooms, "_made_parts", lambda out, parts: seen.update(parts={k: s for k, _, s in parts}) or ((w, 1.0, d), (0.0, 1.0)))
    maker("x.glb", w, d)
    return seen["parts"]["treads"]


def test_a_made_way_up_starts_at_the_front_where_the_player_steps_on_and_climbs_away_from_it(monkeypatch):
    # The piece is made facing south (+z, the side one steps on from: design of room_cover/placement turns it to the plan's side). An escalator up is low at the front and
    # high at the back; one down is high (the floor) at the front and sinks toward the back. A flipped sign would carry the player onto the wrong end.
    up = sorted(_treads(rooms.escalator_up_piece, 1.0, 2.0, monkeypatch), key=lambda b: -b[1][2])        # front (largest z) first
    tops = [b[1][1] for b in up]
    assert tops == sorted(tops) and tops[0] < 0.5 and tops[-1] >= 2.5, "up: the front tread at the floor, the back at the height it leads to"
    down = sorted(_treads(rooms.escalator_down_piece, 1.0, 2.0, monkeypatch), key=lambda b: -b[1][2])
    tops = [b[1][1] for b in down]
    assert tops == sorted(tops, reverse=True) and tops[0] > -0.5 and tops[-1] <= -2.5, "down: the front tread at the floor, sinking to the back"
    for b in up + down:
        assert b[0][2] >= -1.0 - 1e-9 and b[1][2] <= 1.0 + 1e-9, "every tread lies on the two cells' run"


def test_every_escalator_row_has_the_plan_the_piece_is_turned_by_and_one_run_the_maker_is_made_for():
    plans = json.load(open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8"))
    plans = plans.get("rooms", plans)
    for r in table()["made_by_rule"]:
        if "escalator" not in r["kind"]:
            continue
        here = [p for p in plans[r["map"]] if p["kind"] == r["kind"]]
        assert len(here) == 1, (r["map"], "one escalator of the kind in the room, so the made piece has one run and one side")
        assert here[0]["side"] in ("south", "east", "west", "north") and here[0]["size"] == [1.0, 2.0], (r["map"], here[0])
        assert len(here[0]["cells"]) == 2, "the two cells the piece stands on"


OPPOSITE = {"east": "west", "west": "east", "north": "south", "south": "north"}
STEP = {"east": (1, 0), "west": (-1, 0), "south": (0, 1), "north": (0, -1)}


def side_from_landing(cells, landing):
    """The side an escalator is stepped on from, from FireRed's own cells (rooms.rs: the landing is the escalator's warp cell, 0x6A up / 0x6B down; its body is the
    other cell it stands over; one steps on from the side opposite the body): the direction from the landing to the body, turned round."""
    body = [c for c in cells if c != landing]
    assert len(body) == 1, cells
    d = (body[0][0] - landing[0], body[0][1] - landing[1])
    return OPPOSITE[next(k for k, v in STEP.items() if v == d)]


def test_a_made_escalators_side_is_the_one_its_firered_warp_and_body_say_and_a_mirrored_room_faces_the_other_way():
    with open(game_data.data_file("world.json", PROTO), encoding="utf-8") as f:
        maps = {m["source"]: m for m in json.load(f)["maps"]}
    plans = json.load(open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8"))
    plans = plans.get("rooms", plans)
    seen = set()
    for r in table()["made_by_rule"]:
        if "escalator" not in r["kind"]:
            continue
        m = maps[r["map"]]
        plan = next(p for p in plans[r["map"]] if p["kind"] == r["kind"])
        cells = [tuple(c) for c in plan["cells"]]
        width = len(m["tiles"][0])
        warps = [tuple(w["at"]) if isinstance(w, dict) else tuple(w) for w in m["warps"]]
        landing = [c for c in cells if c in warps]
        assert len(landing) == 1, (r["map"], "the escalator's one warp cell")
        assert m["behaviors"][landing[0][1] * width + landing[0][0]] == (0x6A if r["kind"] == "escalator up" else 0x6B), "FireRed's own up / down escalator behaviour"
        assert plan["side"] == side_from_landing(cells, landing[0]), (r["map"], plan["side"])
        seen.add(plan["side"])
    assert seen == {"east"}, "every Center's escalator is laid the same way in FireRed: the belt's body west of its warp"
    # a Center laid the other way round (the body east of the warp) faces the other way: the check tells the two apart, so a plan turned the wrong way is caught
    assert side_from_landing([(5, 6), (6, 6)], (5, 6)) == "west" and side_from_landing([(5, 6), (4, 6)], (5, 6)) == "east"
    assert side_from_landing([(2, 3), (2, 4)], (2, 3)) == "north"


def test_a_piece_the_search_would_take_from_another_kind_of_building_is_made_instead_for_the_kinds_read():
    made = rooms.made_instead_of_anywhere
    for kind in ("shutter", "machine", "plant", "lab machine", "diary"):
        assert made(kind, "anywhere", "piece", False, False), kind
    assert made("shutter", "anywhere", "wall", False, False)
    assert made("machine", "anywhere, none fits: covers under half its cells", "piece", False, False), "a squeezed 'anywhere' pick is made too"
    assert not made("machine", "own building", "piece", False, False), "the room's own building's piece comes first"
    assert not made("machine", "same kind of building", "piece", False, False)
    assert not made("machine", "own room", "piece", False, False)
    assert not made("stairs up", "anywhere", "structure", True, False), "a way between floors is not made here"
    assert not made("machine", "anywhere", "piece", False, True), "a released room keeps what it shipped with"
    assert not made("window", "anywhere", "wall", False, False), "only the kinds read in the 1.3.1 rooms"


GATES = ["Route11_EastEntrance_1F", "Route12_NorthEntrance_1F", "Route15_WestEntrance_1F", "Route16_NorthEntrance_1F", "Route18_EastEntrance_1F"]


def test_a_gates_stairs_are_a_flight_that_starts_where_one_steps_on_and_reaches_the_height_it_leads_to(monkeypatch):
    assert rooms.made_how_for("stairs up") == "stairs_up" and "stairs_up" in rooms.COLOURED
    treads = sorted(_treads(rooms.stairs_up_piece, 3.0, 5.0, monkeypatch), key=lambda b: -b[1][2])        # the front (largest z) first
    tops = [b[1][1] for b in treads]
    assert len(treads) >= 10 and all(a <= b for a, b in zip(tops, tops[1:])), "a step to every 0.45 of its run, each higher than the one before"
    assert tops[0] < 0.5 and tops[-1] >= 0.9 * 2.8, "the front step at the floor, the back at the height it leads to"
    for b in treads:
        assert b[0][2] >= -2.5 - 1e-9 and b[1][2] <= 2.5 + 1e-9 and b[0][0] >= -1.5 and b[1][0] <= 1.5, "every step lies on the flight's cells"


def test_a_flight_on_one_cell_of_run_is_stairs_not_a_ladder(monkeypatch):
    """BUG-d147ac5c: the Celadon Hotel's flight is 2 cells wide and 1 deep (room-plans.json); raised to the full 2.6 in that one cell it stood as a ladder,
    taller than the wall. A flight rises no more than its run: 45 degrees at the steepest."""
    treads = _treads(rooms.stairs_up_piece, 2.0, 1.0, monkeypatch)
    top = max(b[1][1] for b in treads)
    assert len(treads) >= 3 and 0.5 <= top <= 1.0 + 1e-9, top


def test_a_flight_has_smooth_sides_not_a_saw_tooth(tmp_path):
    """BUG-1f1cbd9d: the made flight's side was a stack of blocks, one a tread, with a rail block over each: a bare grey saw tooth in the Centers and the
    gates. Its outer sides are one straight slope, and its treads are a lighter tone than the sides."""
    for maker, w, d in ((rooms.escalator_up_piece, 0.8, 2.0), (rooms.stairs_up_piece, 3.0, 5.0)):
        out = str(tmp_path / (maker.__name__ + '.glb'))
        maker(out, w, d)
        j, blob = rooms.scene_pieces._read_glb(out)
        edge, top = max(abs(v) for a in j["accessors"] if a["type"] == "VEC3" and "max" in a for v in (a["min"][0], a["max"][0])), {}
        for mesh in j["meshes"]:
            for v in rooms.scene_pieces._values(j, blob, mesh["primitives"][0]["attributes"]["POSITION"])[0]:
                if abs(abs(v[0]) - edge) < 1e-6:
                    z = round(v[2], 3)
                    top[z] = max(top.get(z, -9.0), v[1])
        (za, ya), (zb, yb) = min(top.items()), max(top.items())
        off = max(abs(y - (ya + (yb - ya) * (z - za) / (zb - za))) for z, y in top.items())
        assert off < 1e-3, (maker.__name__, off, sorted(top.items()))
        tone = {m["name"]: sum(m["pbrMetallicRoughness"]["baseColorFactor"][:3]) for m in j["materials"]}
        assert tone["treads"] > tone["glass" if "glass" in tone else "sides"] + 0.3, tone      # (an escalator's sides are glass, rooms rule 1)


def test_the_ss_anne_kitchens_counter_is_a_closed_cabinet_not_a_loose_top(tmp_path):
    """BUG-76f6efa9: the galley's hand row took `bm_kitchen01#lumps0`, one lump of a house's kitchen unit: its top and one side, with no cabinet under
    them, so the stove tops hung loose over the floor. No model of the galley has a counter one cell wide that is whole: it is made by rule."""
    with open(os.path.join(PROTO, "rooms.json"), encoding="utf-8") as f:
        data = json.load(f)
    assert rooms.made_how(data, "SSAnne_Kitchen", "counter") == "counter"
    assert not [c for c in data["corrections"] if c["map"] == "SSAnne_Kitchen" and "lumps0" in c.get("piece", "")], "no hand row puts the shell back"
    out = str(tmp_path / "counter.glb")
    rooms.MAKERS["counter"](out, 1.0, 1.0)
    j, blob = rooms.scene_pieces._read_glb(out)
    body = [v for m in j["meshes"] if m["name"].endswith("_body") for v in rooms.scene_pieces._values(j, blob, m["primitives"][0]["attributes"]["POSITION"])[0]]
    lo, hi = [min(v[k] for v in body) for k in range(3)], [max(v[k] for v in body) for k in range(3)]
    assert lo[1] == 0.0 and hi[1] > 0.6 and hi[0] - lo[0] > 0.9 and hi[2] - lo[2] > 0.7, (lo, hi)


def test_every_gate_flight_is_the_one_plan_and_takes_the_rooms_own_flight():
    t = table()
    plans = json.load(open(os.path.join(PROTO, "room-plans.json"), encoding="utf-8"))
    plans = plans.get("rooms", plans)
    for room in GATES:
        assert rooms.made_how(t, room, "stairs up") is None and "stairs up" in rooms.STAIRS_CUT[room], (room, "its own flight, no made row")
        here = [p for p in plans[room] if p["kind"] == "stairs up"]
        assert len(here) == 1 and here[0]["side"] == "west" and here[0]["size"] == [3.0, 5.0] and len(here[0]["cells"]) == 6, (room, here)


def test_a_stairwells_wall_in_one_plane_with_the_flights_side_is_set_behind_it():
    # Rocket Hideout B2F's way up: the tall wall behind the flight and the flight's sloped side both stood at x = -125, drawn through each other in a jagged edge.
    side = {0: [(-125.0, 0.0, 0.0), (-125.0, 0.0, 100.0), (-125.0, 80.0, 0.0)]}
    wall = {0: [(-125.0, 0.0, 0.0), (-125.0, 0.0, 70.0), (-125.0, 200.0, 0.0), (125.0, 0.0, 0.0), (125.0, 0.0, 70.0), (125.0, 200.0, 0.0)]}
    tris = [(3, (0, 1, 2), side), (2, (0, 1, 2), wall), (2, (3, 4, 5), wall)]
    out = rooms.walls_set_back(tris)
    xs = lambda t: {t[2][0][v][0] for v in t[1]}
    assert xs(out[0]) == {-125.0}, 'the flight keeps its side'
    assert xs(out[1]) == {-125.0 + rooms.BACK}, 'the wall stands behind it'
    assert xs(out[2]) == {125.0}, 'a wall face nothing shares a plane with stays'
    assert wall[0][0][0] == -125.0, 'the model as read is not changed'
