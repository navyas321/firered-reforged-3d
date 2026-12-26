"""Nobody is left on a cell a step trigger's script walks the player to: he cannot walk onto a person, and the scene would stand still."""
import json

import anchors


def pier(tmp_path, at, stands_at):
    """A made pier five cells wide over water. RED steps on the trigger at made (2,2) and is walked up to (2,1); FireRed's person stands at
    `at` in FireRed's cells and was laid at `stands_at`."""
    for d in ("zones", "layers"):
        (tmp_path / d).mkdir()
    (tmp_path / "zones" / "pier.json").write_text(json.dumps({"cells": ["~~~~~", ".....", ".....", "~~~~~"]}))
    (tmp_path / "layers" / "pier.json").write_text(json.dumps({
        "zone": "pier", "firered": "pier", "cells": {"trigger:23,33": [2, 2], "npc:6": list(stands_at)},
        "triggers": [{"events": ["trigger:23,33"], "cells": [[2, 2]]}],
        "walks": [{"actor": 255, "steps": ["up"], "ends": [{"from": [2, 2], "to": [2, 1]}]}]}))
    place = {"coords": [{"at": [23, 33]}], "npcs": [{"local_id": 6, "at": list(at)}]}
    theirs = [{"actor": 255, "ends": [((23, 33), (23, 32))]}]
    said = anchors.walk_ends_world(str(tmp_path), {"pier": place}, lambda p: theirs)
    return said, json.loads((tmp_path / "layers" / "pier.json").read_text())["cells"]["npc:6"]


def test_one_laid_on_the_walk_s_end_goes_to_the_next_free_cell(tmp_path):
    # FireRed has him east of the trigger, on the made pier water: the nearest free cell was the walk's own end
    said, cell = pier(tmp_path, at=(24, 33), stands_at=(2, 1))
    assert cell != [2, 1] and cell[1] in (1, 2) and cell != [2, 2]
    assert abs(cell[0] - 2) + abs(cell[1] - 1) == 1
    assert said == ["pier: npc:6 moved off a cell a script walks the player to"]


def test_one_firered_has_on_that_cell_stays(tmp_path):
    said, cell = pier(tmp_path, at=(23, 32), stands_at=(2, 1))
    assert cell == [2, 1] and said == []


def test_one_who_is_elsewhere_stays(tmp_path):
    said, cell = pier(tmp_path, at=(24, 33), stands_at=(4, 1))
    assert cell == [4, 1] and said == []
