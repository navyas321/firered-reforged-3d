"""Saffron's gate houses (kp-landmarks): the house of a gate (469 / 492 / 492 parts at the north, east and west gates) has the gate's entry cell and the walked passage inside
its box. The decor rule left it out whole ('an entry in its box'); a gate's cell takes no building (OB-2 skips gates), so nothing else drew it. A gate cell is no entry's house
now, and the house stays where the model has it: the walked cells of the passage it stands over are cut by SF-5. The map is made up from the real north gate (x 29..36, rows 3..9)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_stage2_rules import rows_map  # noqa: E402


def scene():
    tiles = ['.' * 46 for _ in range(12)]
    for z in range(3, 10):
        tiles[z] = '.' * 26 + 'X' * 18 + '.' * 2
    for z in range(5, 10):
        tiles[z] = tiles[z][:33] + '...' + tiles[z][36:]           # the passage: x 33..35 walked
    fm = rows_map('saffron', tiles)
    house = [dict(key=(1, 0), kind='building', bbox=(29.2, 35.2, 3.0, 7.5), path='town011_00_obj/area07_minka/gate', tris=[], centre=(32.2, 5.2))]
    return fm, house


def test_a_gate_house_stays_where_the_model_has_it_and_is_no_entry_s_house():
    fm, house = scene()
    why = []
    assert area_rules.decor_houses(house, fm, {(1, 0)}, set(), [], [], {(34.5, 5.0)}, set(), why) == (set(), {}), 'today: an entry in its box'
    assert why[0][0] == 'an entry in its box'
    stay, follow = area_rules.decor_houses(house, fm, {(1, 0)}, set(), [], [], set(), set(), gate_cells={(34.5, 5.0)})
    assert stay == {(1, 0)} and follow == {}, (stay, follow)


def test_a_house_beside_no_gate_is_judged_as_before_on_the_walked_passage():
    fm, house = scene()
    why = []
    stay, follow = area_rules.decor_houses(house, fm, {(1, 0)}, set(), [], [], set(), set(), why)
    assert stay == set() and follow == {} and 'FireRed walks' in why[0][0], (stay, why)
