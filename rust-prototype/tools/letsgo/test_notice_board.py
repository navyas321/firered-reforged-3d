"""BL-3264: no part of Let's Go's notice board is drawn (area_rules.notice_boards); other signs are left as they are."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def part(key, path):
    return dict(key=key, path=path)


def test_the_notice_boards_glass_goes_and_a_signpost_stays():
    parts = [part((1, 0), 'object/signboard_keiziban/Transparency_Flag/glass3'),
             part((2, 0), 'object/bm_signboard01_01'),
             part((3, 0), None)]
    assert area_rules.notice_boards(parts) == {(1, 0)}
