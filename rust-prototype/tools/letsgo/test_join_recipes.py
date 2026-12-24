"""Setup's recipe table is one file per row (installer/recipes/), joined by tools/join_recipes.py (D-937) when the game and Setup are built (D-1039).

usage: python -I tools/letsgo/test_join_recipes.py        (or pytest)
- the script writes the join to the path it is given (the way build.rs runs it) and stops by name without one;
- the table as it was at the split (tests/fixtures/recipes-at-split.json: today's file minus its one blank line) is kept: its text is the
  join of the rows that carry a place number, and every one of its rows, every group's own fields and the comment are in the table
  unchanged, in the same order, with only rows added after them (a row is never edited, renumbered or removed);
- the order rule on made-up rows: place numbers first by number, then versions by version then id;
- a row file is named for its id and every id is in the table once.
"""
import importlib.util
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
REPO = os.path.dirname(PROTO)
SCRIPT = os.path.join(REPO, 'tools', 'join_recipes.py')
ROWS = os.path.join(REPO, 'installer', 'recipes')
AT_SPLIT = os.path.join(PROTO, 'tests', 'fixtures', 'recipes-at-split.json')


def skip_if_staged():
    if not os.path.isfile(SCRIPT) or not os.path.isdir(ROWS):
        import pytest
        pytest.skip('no tools/join_recipes.py or installer/recipes beside these tools (a staged copy)')


def script():
    spec = importlib.util.spec_from_file_location('join_recipes', SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def text(path):
    return open(path, encoding='utf-8', newline='').read().replace('\r\n', '\n')


def test_the_script_writes_the_join_where_it_is_told():
    """D-1039: the joined table is in no commit; build.rs of the game and of Setup run `join_recipes.py --out <path>` and embed what it writes."""
    skip_if_staged()
    with tempfile.TemporaryDirectory() as tmp:
        out = os.path.join(tmp, 'recipes.json')
        run = subprocess.run([sys.executable, '-I', SCRIPT, '--out', out], capture_output=True, text=True)
        assert run.returncode == 0, run.stderr
        assert open(out, encoding='utf-8', newline='').read() == script().join(ROWS)
        assert b'\r' not in open(out, 'rb').read(), 'LF line ends'


def test_the_script_without_out_stops_by_name():
    skip_if_staged()
    run = subprocess.run([sys.executable, '-I', SCRIPT], capture_output=True, text=True)
    assert run.returncode != 0 and '--out' in run.stderr


def test_the_table_at_the_split_is_kept():
    skip_if_staged()
    j = script()
    before = json.loads(text(AT_SPLIT))
    now = json.loads(j.join(ROWS))
    assert now['_comment'] == before['_comment']
    split = [g['group'] for g in before['recipes']]      # (a group born since has no numbered row and comes after them)
    assert [g['group'] for g in now['recipes']][:len(split)] == split
    for b, n in zip(before['recipes'], now['recipes']):
        assert {k: v for k, v in n.items() if k != 'rows'} == {k: v for k, v in b.items() if k != 'rows'}, b['group']
        assert n['rows'][:len(b['rows'])] == b['rows'], b['group'] + ': a row of the split table was edited, moved or removed'
    # the split table's own text is the join of the rows that carry a place number
    with tempfile.TemporaryDirectory() as tmp:
        for g in split:
            src = os.path.join(ROWS, g)
            os.makedirs(os.path.join(tmp, g))
            for f in os.listdir(src):
                row = json.load(open(os.path.join(src, f), encoding='utf-8'))
                if f.startswith('_') or isinstance(row['at'], int):
                    open(os.path.join(tmp, g, f), 'w', encoding='utf-8', newline='\n').write(open(os.path.join(src, f), encoding='utf-8', newline='').read())
        order = json.loads(text(os.path.join(ROWS, '_order.json')))
        order['groups'] = split
        open(os.path.join(tmp, '_order.json'), 'w', encoding='utf-8', newline='\n').write(json.dumps(order))
        assert j.join(tmp) == text(AT_SPLIT)


def test_order_rule_on_made_up_rows():
    j = script()
    rows = [dict(id='z', at='0.20.0'), dict(id='a', at='0.20.0'), dict(id='m', at='0.19.10'), dict(id='n', at='0.19.9'), dict(id='r1', at=1), dict(id='r0', at=0)]
    assert [r['id'] for r in sorted(rows, key=j.row_order)] == ['r0', 'r1', 'n', 'm', 'a', 'z']


def test_a_row_file_is_named_for_its_id_and_ids_are_unique():
    skip_if_staged()
    seen = set()
    for g in os.listdir(ROWS):
        src = os.path.join(ROWS, g)
        if not os.path.isdir(src):
            continue
        assert os.path.isfile(os.path.join(src, '_group.json')), g
        for f in os.listdir(src):
            if f.startswith('_'):
                continue
            row = json.load(open(os.path.join(src, f), encoding='utf-8'))
            assert f == row['id'] + '.json', (g, f)
            assert row['id'] not in seen, row['id']
            seen.add(row['id'])
            assert 'at' in row, f
            assert isinstance(row['at'], int) or all(p.isdigit() for p in row['at'].split('.')), (f, row['at'])


if __name__ == '__main__':
    for name, fn in sorted(globals().items()):
        if name.startswith('test_'):
            fn()
    print('ok')


def test_a_row_made_for_1_3_2_or_later_is_keyed_unless_it_says_otherwise():
    """SETUP-MAP-CACHE: older rows and rows with a place number are a floor; later ones are keyed by default, and a row may say `keyed: false`."""
    skip_if_staged()
    j = script()
    assert j.keyed({'id': 'a', 'at': '1.3.2'}) and j.keyed({'id': 'a', 'at': '1.4.0'}) and j.keyed({'id': 'a', 'at': '2.0.0'})
    assert not j.keyed({'id': 'a', 'at': '1.3.1'}) and not j.keyed({'id': 'a', 'at': 12}) and not j.keyed({'id': 'a', 'at': '0.20.0'})
    assert not j.keyed({'id': 'a', 'at': '1.3.2', 'keyed': False}) and j.keyed({'id': 'a', 'at': '1.0.0', 'keyed': True})
    table = json.loads(j.join())
    rows = [r for g in table['recipes'] for r in g['rows']]
    files = {}
    for g in os.listdir(ROWS):
        d = os.path.join(ROWS, g)
        if os.path.isdir(d):
            for f in os.listdir(d):
                if not f.startswith('_') and f.endswith('.json'):
                    files[f[:-5]] = json.load(open(os.path.join(d, f), encoding='utf-8'))
    for r in rows:
        assert bool(r.get('keyed')) == j.keyed(files[r['id']]), r['id']
