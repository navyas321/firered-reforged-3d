"""card silph-4f-plants (BUG-90e88e5d): a row of potted plants that is no rectangle took ONE piece over its box, a low flower bed that read as a strip of grass."""
import json
import os

import import_letsgo_rooms as rooms

HERE = os.path.dirname(os.path.abspath(__file__))


def test_potted_plants_are_never_one_piece_over_their_box_and_a_counter_still_is():
    with open(os.path.join(HERE, "..", "..", "room-plans.json"), encoding="utf-8") as f:
        plan = json.load(f)["rooms"]["SilphCo_4F"]
    group = {tuple(c) for p in plan if p["kind"] == "plant" and min(c[0] for c in p["cells"]) in (7, 9) for c in p["cells"]}
    assert len(group) == 6, group      # (9,17) (10,17) and (7,18) to (10,18): no rectangle
    assert not rooms.offered_one_piece("piece", "plant", False, group)
    assert rooms.offered_one_piece("piece", "counter", False, group)
    assert not rooms.offered_one_piece("piece", "counter", False, {(0, 0), (1, 0)}), "a rectangle is no case of this rule"
    with open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8") as f:
        assert 'if offered_one_piece(info["class"], kind, stairs, group):' in f.read()
