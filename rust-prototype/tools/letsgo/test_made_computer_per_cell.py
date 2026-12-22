"""A made computer stands one to each cell FireRed draws it on (rooms-next): the Mansion's two cabinets and Oak's Lab's four cells held one 0.75 wide machine.
usage: python -m pytest test_made_computer_per_cell.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as rooms  # noqa: E402


def test_a_computer_run_of_four_cells_holds_four_machines(tmp_path):
    made = {}
    whole = rooms._made_parts
    rooms._made_parts = lambda out, parts, *a, **k: made.update({p[0]: p[2] for p in parts}) or whole(out, parts, *a, **k)
    try:
        size, _ = rooms.MAKERS["pc"](str(tmp_path / "pc.glb"), 4.0, 1.0)
        assert [round((lo[0] + hi[0]) / 2, 2) for lo, hi in made["case"]] == [-1.5, -0.5, 0.5, 1.5]
        assert 3.6 < size[0] <= 4.0, size
        rooms.MAKERS["pc"](str(tmp_path / "one.glb"), 0.92, 0.92)
        assert len(made["case"]) == 1, "a single cell is one machine, as before"
    finally:
        rooms._made_parts = whole
    assert rooms.made_by_run("pc"), "a room's runs of other sizes each get their own file"
