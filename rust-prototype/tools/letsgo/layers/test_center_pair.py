"""(12-31, the rule changed: they stand on FireRed's own cells from the nurse where those are free floor, no longer on Let's Go's
two spots; test_center_places.py)

BUG-5e1a7c9d, again: VIRIDIAN's BOY had the YOUNGSTER's corner and the YOUNGSTER stood in the lane from the door, both left of the nurse:
Let's Go's two spots were handed out in the order met. Among their spots a Center's people stand each nearest where FireRed has him."""
from test_center_sides import lay


def test_two_on_one_side_do_not_hold_each_other_s_place():
    got = lay([(12, 5), (4, 7), (2, 3)], [(4, 7), (2, 9), (12, 9)]).cells
    boy, youngster = got["npc:3"], got["npc:4"]
    assert (boy, youngster) == ((6, 10), (4, 6)), got
