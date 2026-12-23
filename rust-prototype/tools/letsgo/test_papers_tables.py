"""FireRed's tiles 2bb and 2c3 of the Silph set are a stack of papers on a table, not a computer (rooms-next): in every room that lays them.
usage: python -m pytest test_papers_tables.py"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402

PROTO = os.path.dirname(os.path.dirname(HERE))


def load(name):
    with open(os.path.join(PROTO, name), encoding="utf-8") as f:
        return json.load(f)


def test_the_two_tiles_are_papers_and_the_monitors_stay_computers():
    kinds = load("room-kinds.json")
    got = {i: r["kind"] for r in kinds["rows"] if r["tileset"] == "secondary/silph_co" for i in r["ids"]}
    assert (got["2bb"], got["2c3"], got["2c4"], got["391"]) == ("papers", "papers", "computer", "computer")
    assert kinds["kinds"]["papers"]["made"] == "papers" and "papers" in rooms.MADE_KINDS


def test_the_rooms_that_lay_them_have_papers_in_their_plans():
    plans = load("room-plans.json")["rooms"]
    for name in ("RocketHideout_B1F", "RocketHideout_B4F", "FiveIsland_RocketWarehouse", "SilphCo_3F", "SilphCo_4F", "SilphCo_5F", "SilphCo_6F", "SilphCo_8F"):
        assert any(p["kind"] == "papers" for p in plans[name]), name


def test_the_table_holds_one_stack_to_each_two_cells(tmp_path):
    made = {}
    whole = rooms._made_parts
    rooms._made_parts = lambda out, parts, *a, **k: made.update({p[0]: p[2] for p in parts}) or whole(out, parts, *a, **k)
    try:
        size, _ = rooms.MAKERS["papers"](str(tmp_path / "p.glb"), 1.0, 4.0)
        assert len(made["folder"]) == 2 and size[2] <= 4.0, (made["folder"], size)
        rooms.MAKERS["papers"](str(tmp_path / "q.glb"), 1.0, 1.0)
        assert len(made["folder"]) == 1 and "top" in made and "legs" in made
    finally:
        rooms._made_parts = whole
    assert rooms.made_by_run("papers")
