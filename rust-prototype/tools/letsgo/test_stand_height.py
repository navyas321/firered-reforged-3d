"""people-on-furniture: the height the game stands a person at on a piece of furniture one stands on (rooms.json `stand`) is the piece's
sitting surface over its middle, for Let's Go's pieces and for the pieces made by rule.
usage: python -m pytest test_stand_height.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_rooms as rooms  # noqa: E402
import room_cover  # noqa: E402


def quad(x0, x1, z0, z1, y):
    """A flat top with corner vertices only: none of its points lies over its own middle."""
    return [((x0, y, z0), (x1, y, z0), (x1, y, z1)), ((x0, y, z0), (x1, y, z1), (x0, y, z1))]


def test_a_chair_is_stood_on_at_its_seat_and_not_at_the_top_of_its_back():
    chair = quad(-0.3, 0.3, -0.3, 0.3, 0.4) + quad(-0.3, 0.3, -0.3, -0.22, 0.86)      # a seat, and the top of a back along one edge
    item = {}
    rooms.stood_on(item, {"stand": True}, chair)
    assert item == {"stand": 0.4}


def test_a_bench_is_stood_on_at_its_seat_and_not_at_its_back():
    """D-1364: the Centers' benches: a seat 0.40 high, its back to 0.90 over a quarter of its depth."""
    bench = quad(-0.9, 0.9, -0.3, 0.3, 0.4) + quad(-0.9, 0.9, -0.3, -0.15, 0.9)
    item = {}
    rooms.stood_on(item, {"stand": True}, bench)
    assert item == {"stand": 0.4}


def test_a_stool_made_by_rule_is_stood_on_at_its_pad(tmp_path):
    path = str(tmp_path / "stool.glb")
    rooms.MAKERS["stool"](path, 1, 1)
    item = {}
    rooms.stood_on(item, {"stand": True}, room_cover.read_glb(path))
    assert item == {"stand": 0.26}


def test_a_piece_nobody_stands_on_has_no_height():
    item = {}
    rooms.stood_on(item, {}, quad(0, 1, 0, 1, 0.5))
    assert item == {}


def test_a_piece_with_nothing_over_its_middle_is_stood_on_at_its_top():
    ring = quad(-0.5, -0.4, -0.5, 0.5, 0.2) + quad(0.4, 0.5, -0.5, 0.5, 0.3)
    item = {}
    rooms.stood_on(item, {"stand": True}, ring)
    assert item == {"stand": 0.3}


def test_both_ways_a_piece_is_written_give_it_its_height():
    with open(os.path.join(HERE, "import_letsgo_rooms.py"), encoding="utf-8") as f:
        source = f.read()
    assert source.count("stood_on(") == 3      # the function, Let's Go's pieces, the pieces made by rule
