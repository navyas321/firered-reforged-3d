"""Where a wall thing hangs (layers/hang.py, design wall-things-design-1227): made-up rooms after the Saffron house, each thing half a cell
deep behind its row's edge, as Let's Go furnishes a wall."""
import hang

GRID = ["            ", " ########## ", " #........# ", " #........# "]
TOWN_MAP = (1.52, 1.31, 0.65)


def room(*taken, top=2.6, z=1.5):
    return {"z": z, "from": 1.5, "to": 10.5, "top": top, "taken": [list(t) + ["x"] for t in taken]}


SET = (6.87, 8.45, 0.0, 1.40)      # the television on its low table
SHELF = (8.66, 10.48, 0.0, 2.30)
FRAMES = ((4.83, 5.79, 1.28, 1.70), (5.94, 6.47, 1.29, 1.98), (4.72, 6.66, 0.0, 0.70))


def test_a_town_map_takes_the_free_wall_over_the_set_and_is_read_east_of_it():
    face = room(SET, SHELF, (1.5, 4.72, 0.0, 2.6), *FRAMES)      # the kitchen and its cupboard
    assert [6.53, 8.6, 1.46, 2.54] in [[round(v, 2) for v in r] for r in hang.free(face)]
    rect, z, act, walked, left = hang.place([face], (9, 1), TOWN_MAP, GRID, {(7, 1)})      # the set is read on (7, 1) first
    assert z == 1.5 and [round(v, 2) for v in rect] == [7.35, 8.6, 1.46, 2.54]
    assert act == (8, 1) and walked == (8, 2)
    assert not any(rect[0] < x1 and rect[1] > x0 and rect[2] < y1 and rect[3] > y0 for x0, x1, y0, y1, _ in face["taken"])


def test_a_wall_thing_is_not_hung_where_no_floor_lies_before_it():
    grid = ["#####", "#####", "#####", "#####", "#####", "#####"]
    assert hang.place([room()], (9, 1), TOWN_MAP, grid, set()) is None


def test_a_room_with_no_free_wall_gives_a_picture_s_rectangle_and_names_the_part_left_out():
    face = room((1.5, 4.0, 0.0, 2.6), (4.9, 10.5, 0.0, 2.6))
    face["taken"] += [[4.0, 4.9, 0.0, 1.2, "desk"], [4.0, 4.9, 1.2, 2.0, "picture01"], [4.0, 4.9, 2.0, 2.6, "shelf"]]
    rect, _, act, _, left = hang.place([face], (3, 1), TOWN_MAP, GRID, set())
    assert left == "picture01" and rect[0] >= 4.0 - 1e-6 and rect[1] <= 4.9 + 1e-6 and act == (4, 1)


def test_a_thing_at_its_own_size_stands_at_its_own_foot_nearest_firered_s_cell():
    rect = hang.place([room()], (3, 1), TOWN_MAP, GRID, set())[0]
    assert rect == [2.74, 4.26, 0.65, 1.96]


def test_a_map_moves_clear_of_a_clock_by_a_part_of_a_cell():
    rect = hang.place([room((6.57, 7.12, 1.73, 2.28))], (6, 1), TOWN_MAP, GRID, set())[0]
    assert round(rect[1], 2) == 6.51 and round(rect[1] - rect[0], 2) == 1.52


def test_a_low_partition_takes_a_telephone_no_higher_than_its_own_top():
    face = room((3.0, 5.0, 0.0, 0.75), top=1.4)
    rect = hang.place([face], (3, 1), (0.6, 0.55, 0.9), GRID, set())[0]
    assert rect[3] <= 1.34 + 1e-6 and (rect[2] >= 0.81 - 1e-6 or rect[1] <= 2.94 + 1e-6)


def test_the_face_nearest_behind_firered_s_cell_is_taken_and_a_full_one_passed_over():
    full = room((1.0, 11.0, 0.0, 3.0))
    far = room(z=0.5)
    assert hang.place([full, far], (3, 1), TOWN_MAP, GRID, set())[1] == 0.5


def test_a_face_far_along_the_wall_does_not_take_a_thing_from_the_wall_right_behind_it():
    """BUG-893e1a13, Silph 7F: the telephone on (17, 10) went to a face a row nearer in depth and 8 cells along."""
    behind = room(z=2.0)
    behind.update({"from": 1.5, "to": 5.0})
    along = room(z=1.0)
    along.update({"from": 7.5, "to": 10.5})
    assert hang.place([along, behind], (3, 1), (0.32, 0.4, 0.55), GRID, set())[1] == 2.0
