"""Diglett's Cave (0.14.0 V-4): the table and the importer's lists, no game file needed.
usage: python test_digletts_cave.py   (or pytest)
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import scenery_kinds  # noqa: E402

CAVE = ('digletts_cave_north_entrance', 'digletts_cave_b1f')
# The south entrance keeps its stand-in look (its ladder pit is filled in kit material: its own piece later).
LEFT_OUT = 'digletts_cave_south_entrance'


def test_the_two_floors_are_in_the_table_as_a_cave_of_their_own_area():
    rows = {r['map']: r for r in json.load(open(os.path.join(HERE, 'letsgo_roots.json'), encoding='utf-8'))['models']}
    for m in CAVE:
        assert rows[m]['area'] == 'r011d01' and rows[m]['cave'] is True and rows[m]['score'] > 0.9
    assert LEFT_OUT not in rows
    assert rows['digletts_cave_b1f']['band'] == [0, 85, 0, 80]
    assert rows['digletts_cave_north_entrance']['band'] == [0, 10, 0, 8]


def test_the_floors_are_drawn_by_the_game_and_the_recipe_says_so():
    text = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    maps = text[text.index('MAPS = {'):text.index('\n}\n', text.index('MAPS = {'))]
    for m in CAVE:
        assert re.search(r"'%s': dict\(" % m, maps)
    assert LEFT_OUT not in maps
    assert scenery_kinds.SCENERY_RECIPE >= 17
