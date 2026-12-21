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
