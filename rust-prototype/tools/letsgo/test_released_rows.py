"""Every row of a released recipe table stays in the table. Setup knows a row by its id: an install whose note holds an id the table no longer lists reads as
"made by a newer version" and its whole group is left alone, so no map of it is made again (review of #1702: three rows of 1.3.2 were deleted).
installer/released_rows.txt is written from the newest release's tag; add the new ids in the turn of a release:
git ls-tree -r --name-only vX.Y.Z -- installer/recipes | sed -n 's|installer/recipes/\\([^/]*\\)/\\(.*\\)\\.json$|\\1/\\2|p' | grep -v '/_' | sort > installer/released_rows.txt"""
import glob
import json
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))


def test_no_released_row_is_gone_from_the_table():
    with open(os.path.join(ROOT, 'installer', 'released_rows.txt'), encoding='utf-8') as f:
        released = f.read().split()
    gone = [r for r in released if not os.path.isfile(os.path.join(ROOT, 'installer', 'recipes', r + '.json'))]
    assert len(released) > 500 and not gone, gone


def test_a_row_added_since_the_published_version_names_none_older():
    """A row that is not in the published list names that release's version or a later one. An older one is a mistyped row (under 1.3.2 it is
    not keyed). The published version itself is right: rows written before the publish and merged after it name it, and Setup reads no row's
    version (updates go by row id), so a publish must not turn them red."""
    with open(os.path.join(ROOT, 'installer', 'Cargo.toml'), encoding='utf-8') as f:
        now = re.search(r'(?m)^version = "([^"]+)"', f.read()).group(1)
    with open(os.path.join(ROOT, 'installer', 'released_rows.txt'), encoding='utf-8') as f:
        released = set(f.read().split())
    at = {}
    for path in glob.glob(os.path.join(ROOT, 'installer', 'recipes', '*', '[!_]*.json')):
        with open(path, encoding='utf-8') as f:
            row = json.load(f)
        if isinstance(row, dict) and isinstance(row.get('at'), str):
            at[os.path.basename(os.path.dirname(path)) + '/' + os.path.basename(path)[:-5]] = tuple(int(n) for n in row['at'].split('.'))
    version = tuple(int(n) for n in now.split('.'))
    if not any(at.get(r) == version for r in released):
        return
    late = sorted(r for r, v in at.items() if r not in released and v < version)
    assert not late, 'added since %s and naming an older one: %s' % (now, late)
