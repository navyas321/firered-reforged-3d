"""hideout-plain-machines (BUG-6fc71f4d): Rocket Hideout B3F's machines are the Hideout's own machine set side by side, not plain grey boxes."""
import json
import os

import import_letsgo_rooms as R

with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "room-kinds.json"), encoding="utf-8") as f:
    MACHINE = json.load(f)["kinds"]["machine"]


def test_the_third_floors_machines_are_the_hideouts_own_machine():
    third = R.scoped(MACHINE, "RocketHideout_B3F")
    assert third.get("piece", "").startswith("t007r08/") and third.get("repeat"), third
    assert not R.scoped(MACHINE, "RocketHideout_B1F").get("piece"), "the other floors keep their own"
