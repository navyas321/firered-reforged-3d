"""BUG-5e1a7bd8, Silph 7F: a keypad lay through two armchairs and no computer was seen (it stood with its desk inside a partition).
All places made up."""
import acts
from test_acts import FLOOR, GRID, room
from world import made_furniture

TAKEN = {"warp:3,4": (3, 4)}
ROW = [[x, 0] for x in range(7)]


def lay(marks, furniture, faces=()):
    return acts.lay(room(marks), GRID, [], {}, TAKEN, FLOOR, (3, 4), (3, 4), None, furniture, faces)


def test_a_thing_is_never_laid_in_a_chair_or_a_sofa():
    for behavior in (0x9E, 0x9A, 0x99):
        furniture = [{"name": "made_obj/bm_chair10_grp", "cells": [[5, 0]]}, {"name": "made_obj/bm_sofa01_grp", "cells": [[4, 0]]}]
        got, _ = lay({(5, 0): behavior}, furniture)
        assert got and got[0]["cell"] not in ([5, 0], [4, 0]), (behavior, got)


def test_a_machine_of_a_table_s_height_lies_on_a_table_or_stands_on_the_floor():
    got, _ = lay({(5, 0): 0x9E}, [{"name": "made_obj/bm_table01", "cells": [[1, 0]]}])
    assert got == [{"cell": [1, 0], "behavior": 0x9E}], got
    assert made_furniture.lift(0x9E, (5, 0), {"furniture": []}, 0.65) == -0.65


def test_a_computer_with_no_free_cell_for_its_desk_is_a_screen_on_a_wall():
    furniture = [{"name": "made_room/wall_made", "cells": ROW[:4]}, {"name": "made_obj/bm_shelf01", "cells": ROW[4:]}]
    faces = [{"z": 1.0, "from": 1.0, "to": 6.0, "top": 3.0, "taken": []}]
    got, left = lay({(3, 0): 0x97}, furniture, faces)
    assert got and "hang" in got[0] and left == [], (got, left)
    assert made_furniture.source(0x97, (3, 0), {"cells": ["..", "##", ".."]}, set(), hung=True) == made_furniture.FROM[0x97]


def test_a_computer_with_a_free_cell_beside_it_keeps_its_desk():
    got, _ = lay({(3, 0): 0x97}, [], [{"z": 1.0, "from": 1.0, "to": 6.0, "top": 3.0, "taken": []}])
    assert got and "hang" not in got[0], got
