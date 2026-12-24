"""Setup runs no rooms stage: every place the game draws is a zone of the made world, so nothing reads rooms.json (owner 12-24)."""
import os

import import_all

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))


def test_the_import_has_no_rooms_stage():
    assert 'import_letsgo_rooms.py' not in [script for script, _ in import_all.STAGES]
    assert 'import_letsgo_rooms.py' not in import_all.READS


def test_setup_s_table_has_no_rooms_group():
    assert not os.path.exists(os.path.join(ROOT, 'installer', 'recipes', 'letsgo_rooms'))
    with open(os.path.join(ROOT, 'installer', 'recipes', '_order.json'), encoding='utf-8') as f:
        assert 'letsgo_rooms' not in f.read()
