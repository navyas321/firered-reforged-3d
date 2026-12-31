"""Every row of a released recipe table stays in the table. Setup knows a row by its id: an install whose note holds an id the table no longer lists reads as
"made by a newer version" and its whole group is left alone, so no map of it is made again (review of #1702: three rows of 1.3.2 were deleted).
installer/released_rows.txt is written from the newest release's tag; add the new ids in the turn of a release:
git ls-tree -r --name-only vX.Y.Z -- installer/recipes | sed -n 's|installer/recipes/\\([^/]*\\)/\\(.*\\)\\.json$|\\1/\\2|p' | grep -v '/_' | sort > installer/released_rows.txt"""
import os
import subprocess

import pytest

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))


def test_no_released_row_is_gone_from_the_table():
    with open(os.path.join(ROOT, 'installer', 'released_rows.txt'), encoding='utf-8') as f:
        released = f.read().split()
    gone = [r for r in released if not os.path.isfile(os.path.join(ROOT, 'installer', 'recipes', r + '.json'))]
    assert len(released) > 500 and not gone, gone


def test_a_published_row_is_never_changed_a_new_one_is_added():
    """Setup knows a row by its id, not its number: an install that ran the published row skips it however its words or places change, so what
    changed never reaches that player (786f6fcbf raised fourth-wall's number for the same id). Against the newest published tag."""
    def git(*a):
        return subprocess.run(['git', '-C', ROOT, *a], capture_output=True, text=True, encoding='utf-8')

    tags = git('tag', '--merged', 'HEAD', '--list', 'v*', '--sort=-version:refname').stdout.split()
    if not tags:
        pytest.skip('no published tag here (a shallow clone)')
    changed = git('diff', '--diff-filter=M', '--name-only', tags[0], '--', 'installer/recipes').stdout.split()
    changed = [f for f in changed if not os.path.basename(f).startswith('_')]
    assert not changed, 'rows of %s changed; leave each and add a new one: %s' % (tags[0], changed)
