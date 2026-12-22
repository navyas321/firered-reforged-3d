"""BUG-a03647f9: FireRed's round bush takes a round bush, the flat hedge keeps its block. No game file is needed.
usage: python -m pytest test_round_bush.py
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import import_letsgo_rooms as rooms  # noqa: E402


def town(metatile):
    return dict(tiles=['...', '.X.', '...'], cells=[0] * 4 + [metatile] + [0] * 4, behaviors=[0] * 9, tilesets=['primary/general', 'secondary/lavender_town'],
                warps=[], signs=[], props=[], connections=[])


def test_a_round_bush_is_round_and_the_flat_hedge_a_block(tmp_path):
    assert area_rules.round_bush(town(0x005), 1, 1) and not area_rules.round_bush(town(0x13E), 1, 1)
    size, ys = rooms.made_fill('hedge', str(tmp_path / 'b.glb'), town(0x005), [1, 1])
    assert ys == [0.0, 0.64] and size[0] <= 1.0 and size[2] <= 1.0, (size, ys)
    assert rooms.made_fill('hedge', str(tmp_path / 'h.glb'), town(0x13E), [1, 1])[1] == [0.0, 0.45]
