"""borrowed-furn-a (BUG-00b2c402): a room draws its own room's or building's part, fitted to each run, before a piece borrowed from another building."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402


def part(w, d, h=0.9):
    """An extent (as `mdl.extent`) of a part w x d cells wide and deep, made facing south with no quarter turn."""
    u = R.UNIT
    return ((0.0, w * u), (0.0, h * u), (0.0, d * u))


BASE = (("item",), part(6.85, 0.9), 0)        # the own part on a base: a 6.85-cell bar, 0.9 deep (a Center's counter)


def test_the_own_part_fitted_to_every_run_is_taken_before_anywhere():
    assert R.own_part_before_anywhere("anywhere", BASE, True, False, [(3.92, 0.92), (0.92, 0.92)])


def test_it_is_taken_only_at_the_step_before_anywhere_and_only_where_the_room_would_draw_nothing_from_the_places_before():
    runs = [(3.92, 0.92)]
    assert not R.own_part_before_anywhere("same kind of building", BASE, True, False, runs)
    assert not R.own_part_before_anywhere("anywhere", BASE, False, False, runs), "a piece the places before it draw: nothing changes"
    assert not R.own_part_before_anywhere("anywhere", None, True, False, runs), "no own part, no fitted one"


def test_a_room_the_newest_release_shipped_keeps_its_pieces():
    assert not R.own_part_before_anywhere("anywhere", BASE, True, True, [(3.92, 0.92)])


def test_a_run_the_part_cannot_fit_keeps_the_old_way():
    assert not R.own_part_before_anywhere("anywhere", (("item",), part(6.85, 4.2), 0), True, False, [(3.92, 0.92)]), "a 4.2 deep lump never fits a 0.92 deep row"


def test_the_search_order_puts_the_own_building_before_anywhere():
    folders = ["t007r01", "t011r04", "r012g01", "t001pc01"]
    models = {"t007r01": ["t007r01/t007r0101_00"], "t011r04": ["t011r04/t011r0402_00", "t011r04/t011r0403_00"], "r012g01": ["r012g01/r012g0101_00"], "t001pc01": ["t001pc01/t001pc01_00"]}
    room = {"map": "SilphCo_3F", "letsgo": "t011r04/t011r0403_00", "building": "house"}
    places = R.search_places(room, "t011r04", folders, [], lambda f: models[f])
    assert [p for p, _ in places] == ["own room", "field kit", "same kind of building", "own building", "anywhere"]
