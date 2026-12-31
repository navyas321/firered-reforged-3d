import json
import os

import pytest

import small_world

KEPT = os.path.join(small_world.DATA, "..", "tests", "fixtures", "made-world")


def _files(folder):
    out = {}
    for base, _, names in os.walk(folder):
        for name in names:
            with open(os.path.join(base, name), encoding="utf-8") as f:
                out[os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/")] = f.read()
    return out


# 12-23: Pewter's guide line lost three stray cells beside it: the path check no longer counts a line's own cells as things reached (held.leaks).
# 12-23: Viridian's road block shuts the whole north road (checks._road), not the one cell of FireRed's trigger.
# 12-23: Viridian's locked-gym line is the steps before the gym's door (lines._before_the_door), not a row across the street.
# 12-23 (D-1580): no FireRed ledge is laid in a zone Let's Go has (acts 59 and the fences left the kept layers).
# 12-23 (card story-people-by-box): Viridian's woman stands by her step box, no longer 28 cells south of it.
# 12-23: Viridian's cut trees shut the way round on foot at [11,31..33]: a gate from before SURF is judged without the water (held.leaks).
# 12-23: Viridian's road-block step is the cell the woman beside it fits (anchors.by_boxes): she no longer stands where the player is put.
# 12-24: a line as wide as the way it stands at spans the zone's way (lines._mouth): Pewter's east line is four cells on the made floor.
# 12-25: the layers mark the doors and gates that are ours ("ours": true); nothing else of the kept world changed.
# 12-25: a step beside somebody keeps FireRed's cells around him (lines._by_its_person): Pewter's east line is its own four cells again.
# 12-25: the walk rules: Pallet's and Pewter's walkers and OAK in his lab take the ends those rules give; only their layers changed.
# 12-26: OAK's lab rival comes to RED's west beside Bulbasaur and Squirtle, as in FireRed: those two walks of the lab's layer only.
# 12-26: a line shorter than twice FireRed's gives each event its own row (lines.event_of): Pewter's layer only, its aide's line.
# 12-26: a walk's end a later pass shut goes where the game stops the walker: OAK's two walks to the lab's desk, that layer only.
# 12-26: a step's own line is not a thing reached by it (held.leaks): Pewter's line loses its stray cell, that layer only.
# 12-28: a layer says who stands on a seat's tile ("seat_sitters", added/seats.py): that key only.
# 12-31 (BUG-5e1a7c80): one sits only where a seat stands under him; the made floors hold no chair, so RED's mother and the Viridian Center's
# gentleman stand: the "sits" key of those two layers only.
def test_the_kept_small_world_is_what_the_script_writes(tmp_path):
    with open(os.path.join(KEPT, "made-from.json"), encoding="utf-8") as f:
        if json.load(f) != small_world.made_from():
            pytest.skip("this tree's data/world.json is not the one the kept small world was made from: nothing to compare")
    small_world.make(str(tmp_path))
    assert _files(str(tmp_path)) == _files(KEPT)


def test_the_small_world_places_every_event(tmp_path):
    report = small_world.make(str(tmp_path))
    for zone in small_world.PLACES:
        line = next(line for line in report.splitlines() if "(%s):" % zone in line)
        # (the Mart's walk to the counter is read from a start a made floor does not give: a fault of the made floor, said by lay.py)
        assert "0 unplaced, %d faults" % (zone == "t002fs01") in line, line
