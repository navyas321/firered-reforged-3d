"""Every row of a released recipe table stays in the table. Setup knows a row by its id: an install whose note holds an id the table no longer lists reads as
"made by a newer version" and its whole group is left alone, so no map of it is made again (review of #1702: three rows of 1.3.2 were deleted).
installer/released_rows.txt is written from the newest release's tag; add the new ids in the turn of a release:
git ls-tree -r --name-only vX.Y.Z -- installer/recipes | sed -n 's|installer/recipes/\\([^/]*\\)/\\(.*\\)\\.json$|\\1/\\2|p' | grep -v '/_' | sort > installer/released_rows.txt"""
import os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))


def test_no_released_row_is_gone_from_the_table():
    with open(os.path.join(ROOT, 'installer', 'released_rows.txt'), encoding='utf-8') as f:
        released = f.read().split()
    # letsgo_rooms is retired whole (no place is drawn from the old rooms): Setup knows the group no more, so no row of it reads as newer.
    gone = [r for r in released if not r.startswith('letsgo_rooms/') and not os.path.isfile(os.path.join(ROOT, 'installer', 'recipes', r + '.json'))]
    assert len(released) > 500 and not gone, gone
