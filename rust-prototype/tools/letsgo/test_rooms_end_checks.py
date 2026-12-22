"""One odd room never costs a Setup its rooms (RC-13a; stop-named-not-fatal). usage: python -m pytest test_rooms_end_checks.py"""
import inspect
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as rooms  # noqa: E402


class Model:
    key = "t/model"

    def name(self, bone):
        return {1: "bm_tv01", 2: "table01", 3: "table02"}[bone]


def test_a_second_kind_takes_another_candidate_than_the_part_the_first_stands_on():
    m = Model()
    chosen = {"TV": dict(mdl=m, bone=1, under=2)}
    assert rooms.taken_bases(chosen) == {("t/model", "table01")}
    m.cand_cache = {(("table",), False, (), False, False): [(0, 2, None), (0, 3, None)]}
    was = rooms.TAKEN_BASES[0]
    try:
        rooms.TAKEN_BASES[0] = rooms.taken_bases(chosen)
        assert [c[1] for c in rooms.Model.candidates(m, ["table"], False)] == [3]
    finally:
        rooms.TAKEN_BASES[0] = was
    # the other order: the table first, then a TV that would stand on it
    assert rooms.draws_a_part_twice(m, 2, {"table": dict(mdl=m, bone=2, under=None)})
    assert not rooms.draws_a_part_twice(m, 3, {"table": dict(mdl=m, bone=2, under=None)})


def test_a_faulty_room_is_named_and_the_others_stand():
    made = lambda *s: {"pieces": {f"k{i}": {"source": x} for i, x in enumerate(s)}}
    manifest = {"rooms": {"A": made("t/m:tv+table01", "t/m:table01"), "B": made("t/m:table01"), "C": made("t/m:chair")}}
    assert [r for r, _ in rooms.end_checks(manifest)] == ["A"]
    assert list(manifest["rooms"]) == ["A", "B", "C"]
    src = inspect.getsource(rooms.import_rooms)
    # (the check reads the rooms this run made, not the whole manifest: a kept room is as the game has it)
    assert src.index('"rooms.json"), "w"') < src.index("in end_checks({") and "raise SystemExit(f\"rooms: a base" not in src
