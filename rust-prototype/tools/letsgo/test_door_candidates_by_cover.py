"""Door candidates that fit an entry are chosen by how their cover matches the cells FireRed blocks, not by the order they were met in
(row door-candidates-by-cover-match; Saffron's buildings[2], made data: FireRed blocks a 3 x 2 block round a door, one candidate covers
a T of 4 of it and the other all of it)."""
import itertools
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp

# Saffron's entry (40, 12): FireRed blocks (39..41, 11) and (39, 12), (41, 12); the door cell (40, 12) is open.
BLOCKED = {(39, 11), (40, 11), (41, 11), (39, 12), (41, 12)}
T = {(39, 12), (40, 11), (40, 12), (41, 12)}                       # doorway_01, scale 0.95
FULL = {(39, 11), (39, 12), (40, 11), (40, 12), (41, 11), (41, 12)}  # area02_road022_build01_door_frame, scale 0.9


def test_the_cover_that_leaves_fewer_blocked_cells_bare_is_chosen_whatever_the_order():
    fits = [(0, T, 'doorway_01'), (1, FULL, 'door_frame')]
    assert imp.choose_by_cover(fits, BLOCKED) == 'door_frame'
    # the same pick when the candidates come in the other order (alone or with other maps' doors taken out of the list)
    flipped = [(0, FULL, 'door_frame'), (1, T, 'doorway_01')]
    assert imp.choose_by_cover(flipped, BLOCKED) == 'door_frame'
    for perm in itertools.permutations(fits):
        assert imp.choose_by_cover(list(perm), BLOCKED) == 'door_frame'


def test_blocked_cells_bare_are_counted_inside_the_box_round_the_covers_only():
    far = BLOCKED | {(5, 5), (60, 40)}       # a wall elsewhere on the map is not this building's
    assert imp.blocked_missing(T, far, (39, 11, 41, 12)) == 2
    assert imp.blocked_missing(FULL, far, (39, 11, 41, 12)) == 0
    assert imp.choose_by_cover([(0, T, 'a'), (1, FULL, 'b')], far) == 'b'


def test_the_order_is_the_last_tie_break():
    same = [(2, FULL, 'later'), (1, set(FULL), 'earlier')]
    assert imp.choose_by_cover(same, BLOCKED) == 'earlier'
    assert imp.choose_by_cover([(3, set(), 'x'), (1, set(), 'y')], BLOCKED) == 'y'     # no cover at all: the order alone


def two_candidates(pinned):
    """place_building for an entry two buildings of the kind fit (neither is the entry's own), on a map whose ground is all walkable but the
    entry's row. Returns the log lines, the records and the records `lighten` was asked to let go."""
    from test_meet_ground import box_building
    from test_area_rules import made_map
    fm = made_map(['XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', 'XXXXXXXX', '........', '........', '........', '........'])
    let_go, made_by = [], []

    def building(name):
        door = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node=name, parts=[(1, 0)], kind='gate')
        return dict(doors=[door], name=name), door

    class Models:
        def aparts(self, rec, trees=True):
            if 'aparts' not in rec:
                made_by.append(rec['name'])
                rec['aparts'] = [box_building(0.0, 8.0, 1.0, 4.5)]
            return rec['aparts']
        boxes = aparts

        def lighten(self, rec):
            let_go.append(rec['name'])
            rec.pop('aparts', None)

    recs = [building('a'), building('b')]
    cands = [(r, d) for r, d in recs]
    entry = dict(at=(3.5, 4.0), kind='gate', map='m', cells=[(3, 4), (4, 4)])
    lines = []
    chosen = imp.place_building(Models(), cands, entry, fm, lambda x, z: 0.0, log=lines.append, pinned=pinned)
    return chosen, lines, let_go, made_by


def test_a_candidate_that_fits_is_judged_once_whether_or_not_the_map_pins_its_fits():
    for pinned in (False, True):
        chosen, lines, _, _ = two_candidates(pinned)
        assert chosen is not None
        assert any('2 building(s) fit' in l for l in lines), (pinned, lines)      # not 4: no candidate is added a second time, squashed


def test_a_model_read_only_to_be_judged_is_let_go_again():
    chosen, _, let_go, made_by = two_candidates(False)
    assert sorted(made_by) == ['a', 'b'] and sorted(let_go) == ['a', 'b'], (made_by, let_go)
