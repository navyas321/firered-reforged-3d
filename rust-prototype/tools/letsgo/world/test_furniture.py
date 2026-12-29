"""A room's furniture by its model's own part names (FORM.md, `furniture`); every part here is made up."""
from world import furniture


def square(x, z, y=0.0, side=100.0):
    a, b, c, d = (x, y, z), (x + side, y, z), (x + side, y, z + side), (x, y, z + side)
    return [[a, b, c], [a, c, d]]


def test_each_part_stands_on_the_cells_its_faces_lie_over():
    got = furniture.of([("made/bm_tv01", square(300, 100)), ("made/bm_shelf01", square(500, 100, side=200.0)), ("made/bm_tv01", square(400, 100))],
                       (1, 0), 8, 6)
    assert got == [{"name": "made/bm_shelf01", "cells": [[4, 1], [5, 1], [4, 2], [5, 2]], "at": [5.0, 0.0, 2.0], "box": [4.0, 1.0, 6.0, 3.0]},
                   {"name": "made/bm_tv01", "cells": [[2, 1], [3, 1]], "at": [3.0, 0.0, 1.5], "box": [2.0, 1.0, 4.0, 2.0]}]


def test_what_hangs_high_and_what_has_no_name_is_no_piece():
    assert furniture.of([("made/bm_lamp", square(100, 100, y=300.0)), ("", square(100, 100))], (0, 0), 8, 6) == []


def test_a_hash_named_part_takes_its_parent_s_name():
    bones = [{"name": "made_room", "parent": -1}, {"name": "bm_kitchen01", "parent": 0}, {"name": "0123456789abcdef0123", "parent": 1}]
    assert furniture.name_of(bones, 2) == "made_room/bm_kitchen01"


def box(x, z, side, low, top, deep=None):
    """The six faces of a block `side` wide (and `deep`) around (x, z), in cells, as Let's Go's units."""
    a, b, c, d = x - side / 2, x + side / 2, z - (deep or side) / 2, z + (deep or side) / 2
    p = [(i * 100, j * 100, k * 100) for i in (a, b) for j in (low, top) for k in (c, d)]
    quads = [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)]
    return [t for q in quads for t in ([p[q[0]], p[q[1]], p[q[2]]], [p[q[0]], p[q[2]], p[q[3]]])]


def cup(x, z, side=0.268, floor=0.521, rim=0.573):
    """A floor with four walls up from its edges: one body."""
    return [t for t in box(x, z, side, floor, rim) if not all(abs(v[1] - rim * 100) < 1e-6 for v in t)]


def disc(x, z, side=0.364, y=0.491):
    return [t for t in box(x, z, side, y, y) if all(abs(v[1] - y * 100) < 1e-6 for v in t)]


def test_a_holder_s_points_are_its_stands_middles_at_the_height_under_them():
    """D-1539 and reports design-stands section 2: stands are found by shape (equal small bodies nested on a bigger holder), never by name."""
    table = box(15.865, 11.53, 2.35, 0.0, 0.48, deep=1.0)
    stands = []
    for x in (15.194, 15.843, 16.517):
        stands += cup(x, 11.513) + disc(x, 11.513) + box(x + 0.1, 11.513, 0.04, 0.521, 0.53)
    lone = box(16.9, 11.2, 0.2, 0.48, 0.6)
    got = furniture.of([("lab/balltable7", table), ("lab/0123456789abcdef0123", stands), ("lab/pot", lone)], (0, 0), 20, 14)
    rows = {r["name"]: r for r in got}
    want = [[15.19, 0.52, 11.51], [15.84, 0.52, 11.51], [16.52, 0.52, 11.51]]
    points = rows["lab/balltable7"]["points"]
    assert len(points) == 3 and all(abs(a - b) <= 0.011 for p, q in zip(points, want) for a, b in zip(p, q)), points
    assert [r["name"] for r in got if "points" in r] == ["lab/balltable7"]


def test_one_stand_alone_gives_no_point_and_a_raised_floor_is_measured_from():
    table = box(3.5, 3.5, 2.0, 1.0, 1.48)
    one = cup(3.0, 3.5, floor=1.52, rim=1.57)
    heights = [[100] * 8 for _ in range(8)]
    assert all("points" not in r for r in furniture.of([("a/table", table), ("a/x", one)], (0, 0), 8, 8, heights))
    two = one + cup(4.0, 3.5, floor=1.52, rim=1.57)
    rows = {r["name"]: r for r in furniture.of([("a/table", table), ("a/x", two)], (0, 0), 8, 8, heights)}
    assert rows["a/table"]["points"] == [[3.0, 1.52, 3.5], [4.0, 1.52, 3.5]]


def test_a_board_above_the_stands_does_not_lift_their_points():
    """A shelf's upper board stands below 1.5 cells too: a point is at the height under its own stand, never on the board over it."""
    table = box(3.5, 3.5, 2.0, 0.0, 0.48)
    cups = cup(3.0, 3.5, floor=0.52, rim=0.57) + cup(4.0, 3.5, floor=0.52, rim=0.57)
    board = box(3.5, 3.5, 2.0, 1.4, 1.46)
    rows = {r["name"]: r for r in furniture.of([("a/table", table), ("a/x", cups), ("a/board", board)], (0, 0), 8, 8)}
    assert rows["a/table"]["points"] == [[3.0, 0.52, 3.5], [4.0, 0.52, 3.5]]


def test_a_stand_s_height_is_looked_for_only_in_bodies_that_lie_over_its_middle(monkeypatch):
    """Every face of the whole room was read for every stand: most of the furniture read's time in step 1 of the world stage."""
    table = box(15.865, 11.53, 2.35, 0.0, 0.48, deep=1.0)
    stands = []
    for x in (15.194, 15.843, 16.517):
        stands += cup(x, 11.513) + disc(x, 11.513) + box(x + 0.1, 11.513, 0.04, 0.521, 0.53)
    far = box(3.0, 3.0, 1.0, 0.0, 2.0)
    real, read_far = furniture.height_under, []

    def counted(triangle, x, z):
        if max(p[0] for p in triangle) < 5:
            read_far.append(1)
        return real(triangle, x, z)
    monkeypatch.setattr(furniture, "height_under", counted)
    got = furniture.of([("lab/balltable7", table), ("lab/0123456789abcdef0123", stands), ("lab/far", far)], (0, 0), 20, 14)
    assert not read_far
    # the same points as when every face of the room was read: the heights come from the cups' and discs' own bodies, over each middle
    assert [r["points"] for r in got if "points" in r] == [[[15.19, 0.52, 11.51], [15.84, 0.52, 11.51], [16.52, 0.52, 11.51]]]


def test_a_face_is_asked_its_height_only_over_its_own_ground(monkeypatch):
    """Step 1 of the world stage still spends most of its furniture read asking faces for a height at points they do not lie over."""
    table = box(15.865, 11.53, 2.35, 0.0, 0.48, deep=1.0)
    stands = []
    for x in (15.194, 15.843, 16.517):
        stands += cup(x, 11.513) + disc(x, 11.513) + box(x + 0.1, 11.513, 0.04, 0.521, 0.53)
    real, asked_off = furniture.height_under, []

    def counted(triangle, x, z):
        if not all(min(p[i] for p in triangle) - 0.011 <= v <= max(p[i] for p in triangle) + 0.011 for i, v in ((0, x), (2, z))):
            asked_off.append(1)
        return real(triangle, x, z)
    monkeypatch.setattr(furniture, "height_under", counted)
    got = furniture.of([("lab/balltable7", table), ("lab/0123456789abcdef0123", stands)], (0, 0), 20, 14)
    assert not asked_off
    assert [r["points"] for r in got if "points" in r] == [[[15.19, 0.52, 11.51], [15.84, 0.52, 11.51], [16.52, 0.52, 11.51]]]


def test_a_frame_as_wide_as_the_room_is_its_wall_and_a_small_one_is_a_thing():
    """Let's Go says "flame" for frame: a Center's wall is com_pc_flame_01; a framed picture is a flame part too, and takes its place."""
    frame = [[(0, 0, 100), (1000, 0, 100), (1000, 300, 100)], [(0, 0, 100), (1000, 300, 100), (0, 300, 100)]]
    faces = furniture.walls([("made/com_pc_flame_01", frame)], (0, 0))
    assert [(f['from'], f['to'], f['taken']) for f in faces] == [(0.0, 10.0, [])], faces
    picture = [[(200, 150, 105), (300, 150, 105), (300, 220, 105)]]
    faces = furniture.walls([("made/com_pc_flame_01", frame), ("made/flame01_02", picture)], (0, 0))
    assert [t[4] for t in faces[0]['taken']] == ['flame01_02'], faces


def test_a_room_s_floor_and_its_wall_s_cap_take_no_wall():
    """Silph Co: the floor part (`shutterfloor_`, with its shutters' sills) and the wall's top (`base_`) stretch over the whole room: taken for
    things, they left no free wall on any face, and the telephones stayed 0.9 up (BUG-893e1a13)."""
    wall = [[(0, 0, 100), (1000, 0, 100), (1000, 160, 100)], [(0, 0, 100), (1000, 160, 100), (0, 160, 100)]]
    floor = [[(-400, 0, 150), (4000, 0, 150), (4000, 340, 150)]]
    cap = [[(0, 156, 100), (1000, 156, 100), (1000, 180, 110)]]
    desk = [[(200, 0, 140), (300, 0, 140), (300, 75, 140)]]
    faces = furniture.walls([("r/wall_r", wall), ("r/floor_r/shutterfloor_r", floor), ("r/base_r", cap), ("made/desk01", desk)], (0, 0))
    assert [t[4] for t in faces[0]['taken']] == ['desk01'], faces[0]['taken']


def test_a_joint_the_holder_s_own_top_covers_is_no_stand():
    """Sevault Canyon's house: the table's four leg joints (top 0.57) under its top (0.65) were read as stand points, so a ball lay inside."""
    table = box(3.5, 3.5, 1.6, 0.51, 0.65)       # the top, a slab; the joints sit inside it
    joints = box(2.8, 2.8, 0.14, 0.51, 0.57) + box(4.2, 2.8, 0.14, 0.51, 0.57)
    rows = {r["name"]: r for r in furniture.of([("a/bm_table03", table), ("a/bm_table03", joints)], (0, 0), 8, 8)}
    assert "points" not in rows["a/bm_table03"], rows["a/bm_table03"].get("points")


def test_a_part_carries_the_box_its_faces_lie_in():
    rows = furniture.of([("a/bm_desk", box(2.65, 3.3, 0.98, 0.0, 0.65, deep=2.34))], (0, 0), 8, 8)
    assert rows[0]["box"] == [2.16, 2.13, 3.14, 4.47]
