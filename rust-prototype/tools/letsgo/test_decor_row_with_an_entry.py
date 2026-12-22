"""Saffron's terrace of decor houses (BUG-c2364d7b): Let's Go draws the houses south of Saffron's road as one row (840 parts, x 17.2..41.3, z 20.2..23.3), and an
entry's cell (27, 21) lies inside its box. The whole row was left out ('an entry in its box') and FireRed's blocked cells under it were filled with plain tan boxes.
Only the parts over the entry's cell go now (the entry's stand-in takes their place); the houses either side are judged as any decor house is. The map is made up
from the real blocked rows (19..21) and the real box; the houses are four of 6 across."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_stage2_rules import rows_map  # noqa: E402


def scene(xs=((18, 24), (24, 30), (30, 36), (36, 42))):
    tiles = ['.' * 46 for _ in range(26)]
    for z in (19, 20, 21):
        tiles[z] = '.' * 18 + 'X' * 26 + '.' * 2
    fm = rows_map('saffron', tiles)
    row = [dict(key=(i, 0), kind='building', bbox=(float(a), float(b), 19.6, 21.4), path='town011_00_obj/area07_minka/x', tris=[],
                centre=((a + b) / 2, 20.5)) for i, (a, b) in enumerate(xs)]
    return fm, row


def test_a_long_row_with_an_entry_in_its_box_loses_only_the_house_over_the_entry():
    fm, row = scene()
    gone = {p['key'] for p in row}
    why = []
    stay, follow = area_rules.decor_houses(row, fm, gone, set(), [], [], {(27, 21)}, set(), why)
    assert stay == {(0, 0), (2, 0), (3, 0)} and follow == {}, (stay, follow, why)
    assert (1, 0) not in stay, 'the house over (27, 21) is the entry stand-in\'s'
    assert why and why[0][0].startswith('an entry in its box'), why


def test_a_short_cluster_with_an_entry_in_its_box_is_still_left_out_whole():
    fm, row = scene(xs=((24, 30),))
    why = []
    stay, follow = area_rules.decor_houses(row, fm, {(0, 0)}, set(), [], [], {(27, 21)}, set(), why)
    assert stay == set() and follow == {} and why[0][0] == 'an entry in its box', (stay, why)


def test_a_long_row_wholly_over_entries_is_left_out_whole_as_before():
    fm, row = scene(xs=((18, 30),))
    why = []
    stay, follow = area_rules.decor_houses(row, fm, {(0, 0)}, set(), [], [], {(27, 21)}, set(), why)
    assert stay == set() and follow == {} and why[0][0] == 'an entry in its box', (stay, why)


def deep_scene():
    """The real row is 3.1 deep (z 20.2..23.3) over blocked rows 19..21: two rows too far south to stand in place, and it touches no building of its own."""
    fm, row = scene()
    for p in row:
        p['bbox'] = (p['bbox'][0], p['bbox'][1], 20.6, 23.6)
    return fm, row


def test_a_row_that_stands_two_rows_too_far_south_is_left_out_unless_the_map_slides_it():
    fm, row = deep_scene()
    gone = {p['key'] for p in row}
    stay, follow = area_rules.decor_houses(row, fm, gone, set(), [], [], {(27, 21)}, set())
    assert stay == set() and follow == {}, 'today: no building to follow, so the whole row is out'
    stay, follow = area_rules.decor_houses(row, fm, gone, set(), [], [], {(27, 21)}, set(), slide=True)
    assert stay == set() and set(follow) == {(0, 0), (2, 0), (3, 0)}, (stay, follow)
    assert {f['dz'] for f in follow.values()} == {-1.75} and {f['dx'] for f in follow.values()} == {0.0}, follow
    assert all(f['kx'] == 1.0 and f['kz'] == 1.0 for f in follow.values())


def test_saffron_is_the_one_map_that_slides_and_its_row_names_it():
    import json
    assert area_rules.DECOR_SLIDE_MAPS == ('saffron',)
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'saffron-houses-south-of-the-road-keep-their-walls.json'), encoding='utf-8'))
    assert row['areas'] == list(area_rules.DECOR_SLIDE_MAPS) and row['at'] == '1.3.2'


# --- a cell no Let's Go door pairs with: the row's own house stands there (the entry has no stand-in) ---------------------------------------
# On the 1.3.1 tour Saffron's (27, 21) showed a generic tan stand-in where the row has a house of its own. An entry of the map with no door of the
# model paired to it and a row house over its cell is CLAIMED by the row: the house stays (no part of the row is taken out for it) and the importer
# draws no stand-in there (the entry is skipped in the buildings pass).

def open_scene(**kw):
    """The terrace of scene(), with the entry's own cell open ('.') as a door's cell is on FireRed's map."""
    fm, row = scene(**kw)
    fm['tiles'][21] = fm['tiles'][21][:27] + '.' + fm['tiles'][21][28:]
    return fm, row


def test_a_claimed_entry_keeps_the_house_of_the_row_over_it():
    fm, row = open_scene()
    gone = {p['key'] for p in row}
    stay, follow = area_rules.decor_houses(row, fm, gone, set(), [], [], set(), set(), claimed={(27, 21)})
    assert stay == {(0, 0), (1, 0), (2, 0), (3, 0)} and follow == {}, (stay, follow)


def test_an_entry_not_claimed_still_takes_its_house_out():
    fm, row = open_scene()
    gone = {p['key'] for p in row}
    stay, follow = area_rules.decor_houses(row, fm, gone, set(), [], [], {(27, 21)}, set())
    assert (1, 0) not in stay, 'unchanged: the stand-in of an entry nobody claims takes the house'


def test_a_claimed_entry_keeps_its_house_when_the_row_is_slid_too():
    fm, row = deep_scene()
    fm['tiles'][21] = fm['tiles'][21][:27] + '.' + fm['tiles'][21][28:]
    gone = {p['key'] for p in row}
    stay, follow = area_rules.decor_houses(row, fm, gone, set(), [], [], set(), set(), slide=True, claimed={(27, 21)})
    assert stay == set() and set(follow) == {(0, 0), (1, 0), (2, 0), (3, 0)}, (stay, follow)
    assert {f['dz'] for f in follow.values()} == {-1.75}


def test_row_claims_names_the_entries_with_no_door_under_a_long_row_house():
    fm, row = open_scene()
    gone = {p['key'] for p in row}
    got = area_rules.row_claims(row, gone, [], {(27, 21), (3, 3)})
    assert got == {(27, 21)}, got      # (3, 3) is under no house
    assert area_rules.row_claims(row, gone, [], set()) == set()
    assert area_rules.row_claims(row, set(), [], {(27, 21)}) == set(), 'parts SF-4 kept for a building are no decor house'
    _, one = open_scene(xs=((24, 30),))
    assert area_rules.row_claims(one, {(0, 0)}, [], {(27, 21)}) == set(), 'a short cluster is one house: out whole, as before'


def test_row_claims_leaves_a_row_with_a_door_part_or_a_door_beside_it_alone():
    fm, row = open_scene()
    gone = {p['key'] for p in row}
    row[1]['kind'] = 'door'
    assert area_rules.row_claims(row, gone, [], {(27, 21)}) == set()
    fm, row = open_scene()
    assert area_rules.row_claims(row, gone, [(27.0, 28.0, 21.9, 22.4)], {(27, 21)}) == set()


def test_the_importer_skips_a_claimed_entry_and_hands_decor_the_claim():
    src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'area_rules.row_claims(' in src and 'claimed=' in src
    i = src.index('def place_entry(e, final=False):')
    assert 'row_claimed' in src[i:i + 900], 'place_entry draws no stand-in for an entry the row claims'


def test_the_claimed_door_has_its_setup_row():
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'saffron-door-in-the-row-has-the-rows-own-house.json'), encoding='utf-8'))
    assert row['areas'] == ['saffron'] and row['at'] == '1.3.2'
