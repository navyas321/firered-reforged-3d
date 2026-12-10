"""Joins installer/recipes/ into installer/recipes.json (D-937).

Each row of Setup's recipe table is a file of its own, installer/recipes/<group>/<row id>.json: the row's object as it is read, plus
"at": the row's place in the list for the rows that existed when the table was split (0, 1, 2, ...), or the version the row is made for
("0.20.0") for every row added since. A group's own fields (all but its rows) are installer/recipes/<group>/_group.json; the table's
comment and the groups' order are installer/recipes/_order.json.

    python tools/join_recipes.py            write installer/recipes.json from the row files
    python tools/join_recipes.py --check    say whether installer/recipes.json is the join (exit 1 when it is not)

A pull request that changes what an import makes adds its row FILE and runs this script; it never edits installer/recipes.json by hand.
The joined file is plain JSON in the layout the table always had (one row per line), written with LF line ends.
"""
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROWS = os.path.join(ROOT, 'installer', 'recipes')
JOINED = os.path.join(ROOT, 'installer', 'recipes.json')


def read(path):
    with open(path, encoding='utf-8') as f:
        return json.load(f)


def version_key(version):
    return tuple(int(p) for p in str(version).split('.'))


def row_order(row):
    """Rows with a place number first, by number; then rows with a version, by version then id."""
    at = row['at']
    if isinstance(at, int) and not isinstance(at, bool):
        return (0, at, (), row['id'])
    return (1, 0, version_key(at), row['id'])


def dumps(value):
    return json.dumps(value, ensure_ascii=False)


def join(root=ROWS):
    """The text of installer/recipes.json for the row files under `root`."""
    order = read(os.path.join(root, '_order.json'))
    out = ['{', '  "_comment": %s,' % dumps(order['_comment']), '  "recipes": [']
    groups = order['groups']
    for g, name in enumerate(groups):
        folder = os.path.join(root, name)
        head = read(os.path.join(folder, '_group.json'))
        rows = []
        for f in sorted(os.listdir(folder)):
            if f.startswith('_') or not f.endswith('.json'):
                continue
            row = read(os.path.join(folder, f))
            if f != row.get('id', '') + '.json':
                raise SystemExit('%s: the file is not named for its row id %r' % (os.path.join(folder, f), row.get('id')))
            rows.append(row)
        rows.sort(key=row_order)
        lines = []
        for row in rows:
            body = {k: v for k, v in row.items() if k != 'at'}
            lines.append('      ' + dumps(body))
        end = ',' if g < len(groups) - 1 else ''
        if lines:
            out.append('    ' + dumps(head)[:-1] + ', "rows": [')
            out.append(',\n'.join(lines))
            out.append('    ]}' + end)
        else:
            out.append('    ' + dumps(head)[:-1] + ', "rows": []}' + end)
    out += ['  ]', '}']
    return '\n'.join(out) + '\n'


def main(argv):
    text = join()
    if '--check' in argv:
        have = open(JOINED, encoding='utf-8', newline='').read().replace('\r\n', '\n')
        if have != text:
            print("installer/recipes.json is not the join of installer/recipes/. The rule: on a conflict in installer/recipes.json take the line's side, make your row a file, run tools/join_recipes.py")
            return 1
        print('installer/recipes.json is the join of installer/recipes/')
        return 0
    with open(JOINED, 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)
    print('wrote installer/recipes.json')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
