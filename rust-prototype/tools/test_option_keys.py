"""The options screen's keys: one table (option-keys.json), no key twice, and every file that names a key agrees with it."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TABLE = json.loads((ROOT / 'option-keys.json').read_text(encoding='utf-8'))


def source(name):
    return (ROOT / 'src' / name).read_text(encoding='utf-8')


def test_no_key_stands_twice():
    keys = list(TABLE['rows'].values()) + list(TABLE['reserved'].values())
    twice = sorted({k for k in keys if keys.count(k) > 1})
    assert not twice, f'a key used twice: {twice} (rows: {[n for n, k in {**TABLE["rows"], **TABLE["reserved"]}.items() if k in twice]})'


def test_the_rows_of_option_screen_are_the_table():
    rows = dict((label, key) for key, label in re.findall(r'row\(KeyCode::(\w+), "([^"]+)"', source('option_screen.rs')))
    assert rows == TABLE['rows']


def test_gamepad_walks_the_table_keys():
    walked = re.findall(r'\("([^"]+)", KeyCode::(\w+)\)', source('gamepad.rs'))
    assert walked
    for label, key in walked:
        assert TABLE['rows'].get(label) == key, f'{label}: gamepad.rs says {key}, the table {TABLE["rows"].get(label)}'


def test_main_answers_only_keys_of_the_table_and_each_once():
    picks = re.findall(r'pick == Some\(KeyCode::(\w+)\)', source('main.rs'))
    assert len(picks) == len(set(picks)), f'a key answered twice in main.rs: {sorted({k for k in picks if picks.count(k) > 1})}'
    known = set(TABLE['rows'].values()) | set(TABLE['reserved'].values())
    assert not [k for k in picks if k not in known], [k for k in picks if k not in known]
