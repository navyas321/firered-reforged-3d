"""A gate walked round is widened to the gap (close.py); every floor here is made up."""
import close


def floor(*rows):
    return {(x, y) for y, row in enumerate(rows) for x, c in enumerate(row) if c == "."}


def test_the_fewest_cells_that_part_the_way_from_what_lies_behind():
    """A tree in a gap three wide: Let's Go's path goes round it."""
    room = floor(".......",
                 ".......",
                 "...#...",
                 "...#...")
    got = close.cut(room, {(0, 0)}, {(6, 0)}, {(3, y) for y in range(4)})
    assert got == {(3, 0), (3, 1)}


def test_no_cells_where_they_are_already_parted_and_none_where_it_cannot_be_done():
    assert close.cut(floor(".#."), {(0, 0)}, {(2, 0)}, {(1, 0)}) == set()
    assert close.cut(floor("..."), {(0, 0)}, {(2, 0)}, set()) is None


def test_a_tree_walked_round_gets_trees_across_the_rest_of_the_gap_and_keeps_what_is_reached():
    room = floor(".......",
                 ".......",
                 ".......")
    layer = {"firered": "town", "zone": "z", "trees": [[3, 0]], "cells": {}}
    case = dict(place="town", kind="cut", layer=layer, floor=room - {(3, 0)}, sources={(0, 0)}, sinks={(6, 0)}, kept={(1, 2)})
    left = close.widen([case])
    assert left == [] and sorted(map(tuple, layer["trees"])) == [(3, 0), (3, 1), (3, 2)]
    assert close.widen([dict(case, kind="flute", layer={"firered": "town", "zone": "z", "cells": {}})]) == [("town", "flute")], "a person cannot be widened"


def test_what_firered_has_on_a_cell_stands_there_for_good_and_open_ground_widens_the_gate():
    room = floor(".......",
                 ".......",
                 ".......")
    layer = {"firered": "town", "zone": "z", "trees": [[3, 1]], "cells": {}}
    case = dict(place="town", kind="cut", layer=layer, floor=room - {(3, 1)}, sources={(0, 0)}, sinks={(6, 0)}, kept=set(),
                fr_shut=lambda c: "fence" if c == (3, 0) else None)
    assert close.widen([case]) == []
    assert layer["blocked"] == [{"cell": [3, 0], "what": "fence"}] and sorted(map(tuple, layer["trees"])) == [(3, 1), (3, 2)]


def test_a_plan_cell_stands_for_the_firered_cell_as_far_from_its_nearest_anchor():
    place = {"tiles": ["a" * 8] * 8, "cells": [0x3000 | 1] * 64, "behaviors": [0] * 64, "fence_metatiles": [7], "npcs": [], "signs": [], "coords": [], "warps": []}
    place["cells"][2 * 8 + 5] = 0x0400 | 7
    place["cells"][2 * 8 + 6] = 0x0400 | 9
    shut = close.stands_on(place, {"named": [[1, 2, 11, 12]], "cells": {}})
    assert shut((15, 12)) == "fence" and shut((16, 12)) == "wall" and shut((12, 12)) is None


def test_the_written_layers_are_widened_in_their_files(tmp_path, monkeypatch):
    import held
    (tmp_path / "zones").mkdir()
    (tmp_path / "layers").mkdir()
    (tmp_path / "zones" / "z.json").write_text('{"zone": "z"}')
    (tmp_path / "layers" / "z.json").write_text('{"zone": "z", "firered": "town", "trees": [[3, 0]], "cells": {}}')

    def leaks(maps, zones, layers, gates, cases):
        cases.append(dict(place="town", kind="cut", layer=layers[0], floor=floor(".......") | {(x, 1) for x in range(7)}, sources={(0, 0)}, sinks={(6, 0)}, kept=set()))

    monkeypatch.setattr(held, "leaks", leaks)
    place = {"tiles": ["a"], "cells": [0], "npcs": [], "signs": [], "coords": [], "warps": []}
    assert close.lay(str(tmp_path), {"town": place}) == []
    assert '[3,1]' in (tmp_path / "layers" / "z.json").read_text()


def test_a_person_who_holds_a_way_stands_in_its_narrowest_cell():
    """Snorlax on a road Let's Go made a cell wider: no wall is made on FireRed's open road, he is moved into the gap."""
    room = floor("....#..",
                 ".......",
                 "....#..")
    layer = {"firered": "town", "zone": "z", "cells": {"npc:1": [2, 1]}}
    case = dict(place="town", kind="flute", layer=layer, floor=room - {(2, 1)}, sources={(0, 0)}, sinks={(6, 0)}, kept=set(), people=["npc:1"])
    assert close.widen([case]) == [] and layer["cells"]["npc:1"] in ([3, 1], [4, 1])
    wide = dict(case, floor=floor(".......", ".......", "......."), layer={"firered": "town", "zone": "z", "cells": {"npc:1": [2, 1]}})
    assert close.widen([wide]) == [("town", "flute")] and wide["layer"]["cells"]["npc:1"] == [2, 1], "one person cannot fill three cells"
