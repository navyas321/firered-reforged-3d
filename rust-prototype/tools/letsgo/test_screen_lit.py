"""The nurse's screen is lit: the field kit keeps the Center monitor's picture as a part of its own beside the frame's (com_pc_display_02, under
alpha_model), and the piece took the frame alone. Made-up bones; no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402


def test_the_monitors_picture_is_part_of_the_monitor():
    m = {'bones': [{'name': n, 'parent': p} for n, p in [('pc_machine', -1), ('com_pc_display', 0), ('alpha_model', -1), ('com_pc_display_02', 2)]]}
    R.join_kit_parts('pc_machine', m)
    assert m['bones'][3]['parent'] == 1
    other = {'bones': [{'name': 'com_pc_display', 'parent': -1}, {'name': 'com_pc_display_02', 'parent': -1}]}
    R.join_kit_parts('other_model', other)
    assert other['bones'][1]['parent'] == -1
