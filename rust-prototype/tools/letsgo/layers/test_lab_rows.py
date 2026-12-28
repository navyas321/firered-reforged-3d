"""Oak's lab: the one shut cell Let's Go draws nothing on is floor, and OAK's walk with the dexes ends on it (the unseen test counted it)."""
import json
import os

import plan


def test_the_lab_s_unseen_cell_is_opened():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "rows", "t001r0301.json"), encoding="utf-8") as f:
        file = json.load(f)
    assert plan.rows_cut(file) == [(16, 14)]
