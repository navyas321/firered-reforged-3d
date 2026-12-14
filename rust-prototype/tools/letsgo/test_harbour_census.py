"""S12 (SSANNE-whole-fix): the S.S. ANNE's rooms keep their doors, stairs and porthole count (tools/world_gaps_known.json "ship_rooms")."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import harbour_census  # noqa: E402


def _held():
    return json.load(open(os.path.join(HERE, '..', 'world_gaps_known.json'), encoding='utf-8'))['ship_rooms']


def _plans():
    proto = os.path.normpath(os.path.join(HERE, '..', '..'))
    return json.load(open(os.path.join(proto, 'room-plans.json'), encoding='utf-8'))['rooms']


def test_the_ship_rooms_do_not_get_worse():
    got = harbour_census.ship_rooms(os.path.normpath(os.path.join(HERE, '..', '..')))
    assert harbour_census.ship_faults(got, _held()) == [], got


def test_the_census_says_nothing_of_the_ship_as_drawn_and_something_of_a_ship_without_its_doors():
    """W10: the S.S. ANNE as the game draws it has no fault; the same plans with every cabin door and every stairs taken out have some."""
    plans = _plans()
    assert harbour_census.ship_faults(harbour_census.ship_rooms_in(plans), _held()) == []
    bare = {n: [p for p in ps if p['kind'] not in ('cabin door', 'stairs', 'stairs up', 'stairs down')] for n, ps in plans.items()}
    assert len(harbour_census.ship_faults(harbour_census.ship_rooms_in(bare), _held())) >= 2
