"""The Mansion's one rule (D-1957): in each state of the switch the made floor falls into FireRed's rooms, judged with every gate at once,
and no thing leaves its room. gates.settle is the last mover of a lay."""
import gates
import rooms

FLAG = 620


def grid(*rows):
    return {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."}


def gate(cells, sense):
    return {"cells": [list(c) for c in cells], "make": "mansion_gate", "opens": [{"flag": FLAG, "set": sense}]}


def lay(fr_rows, fr_gates, rows, things, gates_, doors=(), spot=None):
    """`fr_gates`: [(FireRed cell, sense)]; `things`: {id: (FireRed cell, made cell)}; `gates_`: [(made cells, FireRed cells, sense)]."""
    theirs = [grid(*fr_rows) - {c for c, s in fr_gates if s != on} for on in (False, True)]
    layer = {"cells": {i: list(m) for i, (_, m) in things.items()},
             "gates": [gate(made, s) for made, _, s in gates_], "named": [[*f, *made[min(i, len(made) - 1)]] for made, fr, _ in gates_ for i, f in enumerate(fr)]}
    if spot:
        layer["gates"][0]["spot"] = spot      # one of Let's Go's own shutters: it never moves
    place = {"npcs": [{"local_id": int(i.split(":")[1]), "at": list(f)} for i, (f, _) in things.items() if i.startswith("npc:")]}
    for i, (f, _) in things.items():
        assert i.startswith("npc:") or tuple(map(int, i.split(":")[1].split(","))) == tuple(f)
    zone = {"cells": list(rows)}
    size = len(fr_rows[0]) * len(fr_rows)      # every warp a landing, but the `doors`
    place.update(warps=[{"at": list(f), "map": "m"} for i, (f, _) in things.items() if i.startswith("warp:")], tiles=[[0] * len(fr_rows[0])] * len(fr_rows),
                 cells=[0] * size, behaviors=[0x69 if (k % len(fr_rows[0]), k // len(fr_rows[0])) in doors else 0 for k in range(size)])
    gates.settle(layer, place, zone, theirs)
    return layer, zone, theirs


def joined(floor, shut, a, b):
    parts = rooms.parts(floor - shut)
    return any(a in p and b in p for p in parts)


def shut(layer, on):
    return {tuple(c) for g in layer["gates"] if any(o["set"] != on for o in g["opens"]) for c in g["cells"]}


# Since D-1962 a cut is weighed by what never moves alone, so the things that stand for a room here are its doors.
def same_as_fire_red(layer, zone, theirs, things):
    ids = sorted(things)
    for on in (False, True):
        for i, a in enumerate(ids):
            for b in ids[:i]:
                ours = joined(grid(*zone["cells"]), shut(layer, on), tuple(layer["cells"][a]), tuple(layer["cells"][b]))
                assert ours == joined(theirs[on], set(), things[a][0], things[b][0]), (on, a, b, [g["cells"] for g in layer["gates"]])


def test_two_gates_in_a_row_over_an_empty_hall_take_the_two_cuts_in_firered_s_order():
    things = {"npc:1": ((0, 0), (0, 0)), "npc:2": ((8, 0), (10, 0))}
    fr_gates = [((3, 0), True), ((5, 0), True)]
    rows = ["..........."]
    layer, zone, theirs = lay(["........."], fr_gates, rows, things, [([(1, 0)], [(3, 0)], True), ([(2, 0)], [(5, 0)], True)])
    cells = [tuple(g["cells"][0]) for g in layer["gates"]]
    assert cells[0][0] < cells[1][0] and 0 < cells[0][0] and cells[1][0] < 10, cells
    same_as_fire_red(layer, zone, theirs, things)


def test_a_gate_is_laid_on_every_way_between_its_two_rooms():
    things = {"warp:0,0": ((0, 0), (0, 1)), "warp:4,0": ((4, 0), (6, 1))}
    rows = ["...#...", ".......", "...#...", "......."]
    layer, zone, theirs = lay(["....."], [((2, 0), True)], rows, things, [([(3, 1)], [(2, 0)], True)], doors=[(0, 0), (4, 0)])
    assert {tuple(c) for g in layer["gates"] for c in g["cells"]} == {(3, 1), (3, 3)}
    assert {g["opens"][0]["set"] for g in layer["gates"]} == {True}
    same_as_fire_red(layer, zone, theirs, things)


def test_a_gate_whose_rooms_let_s_go_walls_apart_stands_on_the_wall_between_them():
    things = {"warp:0,0": ((0, 0), (0, 0)), "warp:4,0": ((4, 0), (4, 0))}
    rows = ["..#..", "..#..", "..#..", "..#..", "..#.."]
    fr = [".....", "#####", "....."]
    layer, zone, theirs = lay(fr, [((2, 0), True)], rows, things, [([(0, 3)], [(2, 0)], True)], doors=[(0, 0), (4, 0)])
    cells = {tuple(c) for g in layer["gates"] for c in g["cells"]}
    assert cells and all(x in (1, 3) for x, _ in cells), cells


def test_a_thing_is_moved_only_inside_its_own_firered_room():
    """A hall's ball in the shut room, and a pocket three cells off through a wall that the whole walk reaches."""
    things = {"warp:0,0": ((0, 0), (0, 0)), "npc:2": ((1, 0), (5, 0)), "warp:6,0": ((6, 0), (6, 0))}
    rows = ["....#..", "....#..", "......."]
    layer, zone, theirs = lay([".......", ], [((3, 0), True)], rows, things, [([(4, 2)], [(3, 0)], True)], doors=[(0, 0), (6, 0)])
    same_as_fire_red(layer, zone, theirs, things)


def test_a_landing_lies_in_the_room_its_gate_shuts():
    things = {"warp:0,0": ((0, 0), (0, 0)), "warp:4,0": ((4, 0), (1, 0))}
    layer, zone, theirs = lay(["....."], [((2, 0), True)], ["......"], things, [([(3, 0)], [(2, 0)], True)], doors=[(0, 0)])
    same_as_fire_red(layer, zone, theirs, things)


def test_no_barrier_parts_two_things_of_one_firered_room():
    things = {"warp:0,0": ((0, 0), (0, 0)), "npc:2": ((1, 0), (2, 0)), "warp:4,0": ((4, 0), (6, 0))}
    rows = ["......."]
    layer, zone, theirs = lay(["....."], [((2, 0), True)], rows, things, [([(1, 0)], [(2, 0)], True)], doors=[(0, 0), (4, 0)])
    assert len(layer["gates"]) == 1      # (where it stands between the doors is free: who stands on the other side of it moves)
    same_as_fire_red(layer, zone, theirs, things)


def test_the_rule_is_the_last_mover_of_a_lay(tmp_path, monkeypatch):
    """Every pass of lay.lay that moves a thing or shuts a cell has run when the Mansion's rule is applied."""
    import lay
    (tmp_path / "index.json").write_text("{}")
    (tmp_path / "world.json").write_text('{"maps": []}')
    (tmp_path / "field.json").write_text("{}")
    done = []
    movers = {"plan": ("run", "write", "report"), "close": ("lay", "turned_world"), "bed_row": ("lay",), "own_people": ("lay",), "pads": ("keep_rooms_world",), "met": ("mend_world",),
              "anchors": ("penned_world", "off_rocks_world", "flanked_world", "walk_ends_world"), "gates": ("signs_on_doors_of", "off_gates_of", "apart_of", "freed_of", "settle_of"),
              "alias": ("read",), "way": ("clear",), "off_table": ("stand_under",), "poses": ("lay",), "audience": ("lay",), "unseen_walls": ("lay",),
              "walks": ("ground_ends",)}
    for module, names in movers.items():
        for name in names:
            monkeypatch.setattr(getattr(lay, module), name, lambda *a, _n=module + "." + name, **k: done.append(_n) or ([] if _n != "plan.report" else ""))
    monkeypatch.setattr(lay.gates, "mark_ours", lambda *a: done.append("gates.mark_ours"))
    lay.lay(str(tmp_path), str(tmp_path), None)
    done = [d for d in done if d != "plan.report"]
    assert done[-2:] == ["gates.settle_of", "gates.mark_ours"], done[-4:]


def test_a_door_firered_takes_the_player_from_never_moves():
    """The Mansion's stairs are Let's Go's own doors: the rule moves what is beside them, never them."""
    things = {"warp:0,0": ((0, 0), (0, 0)), "warp:4,0": ((4, 0), (1, 0))}
    layer, _, _ = lay(["....."], [((2, 0), True)], ["......"], things, [([(3, 0)], [(2, 0)], True)], doors=[(0, 0), (4, 0)])
    assert layer["cells"]["warp:4,0"] == [1, 0]


def test_a_cut_is_weighed_by_the_things_that_never_move():
    """The Mansion's 2F: a hall's person laid on the stair's side of a cut made its barrier read as no gain, and he, at home with no barrier,
    was not moved."""
    things = {"warp:0,0": ((0, 0), (0, 0)), "npc:2": ((4, 0), (1, 2)), "npc:3": ((5, 0), (0, 2)), "warp:5,0": ((5, 0), (4, 0))}
    rows = ["..#..", ".....", "..#.."]
    layer, zone, theirs = lay(["......"], [((2, 0), False)], rows, things, [([(4, 1)], [(2, 0)], False)], doors=[(0, 0), (5, 0)])
    same_as_fire_red(layer, zone, theirs, things)


def test_a_room_with_no_door_of_its_own_is_the_piece_across_its_gate():
    """The Mansion's July 10th diary: it lay outside its room, and the rule shut it in where it lay."""
    things = {"warp:0,0": ((0, 0), (0, 0)), "sign:4,0": ((4, 0), (2, 0))}
    layer, zone, theirs = lay(["....."], [((3, 0), True)], ["......"], things, [([(4, 0)], [(3, 0)], True)], doors=[(0, 0)], spot="s")
    assert [g["cells"] for g in layer["gates"]] == [[[4, 0]]] and layer["cells"]["sign:4,0"] == [5, 0]


def test_a_gate_beside_an_empty_hall_stands_in_that_hall_at_firered_s_length():
    """The Mansion's 1F: FireRed's second gate of a chain, two cells and more, shrank to one cell in the stairs' room."""
    things = {"warp:0,0": ((0, 0), (0, 0))}
    theirs_rows = [".....", "....."]
    layer, _, _ = lay(theirs_rows, [((2, 0), True), ((2, 1), True)], ["..#...", "..#..."], things, [([(1, 0)], [(2, 0), (2, 1)], True)], doors=[(0, 0)])
    assert {tuple(c) for g in layer["gates"] for c in g["cells"]} == {(3, 0), (3, 1)}
