"""card silph-desks-blocks (BUG-0d2e0eb3): FireRed's grey tables on the Silph floors were named wall, so the game drew white blocks. They are a kind of their own, made by rule."""
import os

import import_letsgo_rooms as rooms
from test_tile_colour import colour_of_glb

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, "..", "..")
TABLE = ("313", "314", "315", "31b", "31c", "31d", "323", "324", "325", "36d", "36e", "36f")


def test_every_tile_of_the_grey_tables_is_named_a_desk_and_no_wall():
    with open(os.path.join(PROTO, "tools", "room-kinds-names.txt"), encoding="utf-8") as f:
        rows = [[c.strip() for c in line.split("|")] for line in f if line.startswith("SilphCo |")]
    named = {i: row[2] for row in rows for i in row[1].split()}
    assert {named[i] for i in TABLE} == {"office desk"}, {i: named[i] for i in TABLE}


def test_the_desk_is_the_maker_no_lets_go_part_is_asked_for_and_stands_within_its_cells(tmp_path):
    assert "office_desk" in rooms.MADE_KINDS and "office_desk" in rooms.COLOURED and rooms.MAKERS["office_desk"] is rooms.office_desk_piece
    for w, d in ((3.0, 1.0), (1.0, 1.0), (2.0, 2.0)):
        size, ys = rooms.office_desk_piece(str(tmp_path / "d.glb"), w, d, colour=(0.8, 0.8, 0.84))
        assert size[0] <= w and size[2] <= d and 0.6 < ys[1] < 1.2, (w, d, size, ys)
    assert colour_of_glb(str(tmp_path / "d.glb"))[0]
