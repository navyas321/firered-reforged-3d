"""S12 (SSANNE-whole-fix): the S.S. ANNE's rooms keep their doors, stairs and porthole count (tools/world_gaps_known.json "ship_rooms")."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import harbour_census  # noqa: E402


def test_the_ship_rooms_do_not_get_worse():
    proto = os.path.normpath(os.path.join(HERE, '..', '..'))
    held = json.load(open(os.path.join(HERE, '..', 'world_gaps_known.json'), encoding='utf-8'))['ship_rooms']
    got = harbour_census.ship_rooms(proto)
    assert got['cabin door'] >= held['doors_at_least'], got
    assert got['stairs'] >= held['stairs_at_least'], got
    assert got['porthole'] <= held['portholes_at_most'], got
