"""Joins installer/recipes/ into Setup's recipe table (D-937, D-1039).

Each row of Setup's recipe table is a file of its own, installer/recipes/<group>/<row id>.json: the row's object as it is read, plus
"at": the row's place in the list for the rows that existed when the table was split (0, 1, 2, ...), or the version the row is made for
("0.20.0") for every row added since. A group's own fields (all but its rows) are installer/recipes/<group>/_group.json; the table's
comment and the groups' order are installer/recipes/_order.json.

    python tools/join_recipes.py --out <path>    write the joined table to <path>

The joined table is NOT in the repository (D-1039): the build makes it from the row files. The game's and Setup's build.rs each run this
script into their own output folder and embed that file; the Python tools read it through `join()`. A pull request that changes what an
import makes adds its row FILE and nothing else. The table is plain JSON in the layout it always had (one row per line), written with LF
line ends.
"""
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROWS = os.path.join(ROOT, 'installer', 'recipes')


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


KEYED_FROM = (1, 3, 2)      # SETUP-MAP-CACHE: a row made for 1.3.2 or later is keyed unless it says "keyed": false (a map whose key stands is not made again for it)


def keyed(row):
    """The row's `keyed` as the table carries it: its own word, else true for a row made for KEYED_FROM or later (the rows with a place number are older)."""
    if 'keyed' in row:
        return bool(row['keyed'])
    at = row['at']
    return isinstance(at, str) and version_key(at) >= KEYED_FROM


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
            if keyed(row):
                body['keyed'] = True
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
    if len(argv) != 2 or argv[0] != '--out':
        raise SystemExit('usage: python tools/join_recipes.py --out <path>')
    text = join()
    with open(argv[1], 'w', encoding='utf-8', newline='\n') as f:
        f.write(text)
    print('wrote ' + argv[1])
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
