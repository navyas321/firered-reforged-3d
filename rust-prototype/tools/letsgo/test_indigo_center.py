#!/usr/bin/env python3
"""The Indigo Center's room made to its end from the real files: each statue stands with its creature on its pillar, and the cells the Champion room's
floor, lent to it, leaves bare are named for the game to tile."""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.join(HERE, '..', '..')
sys.path.insert(0, HERE)
import import_letsgo_rooms as R  # noqa: E402

ROOM = 'IndigoPlateau_PokemonCenter_1F'


def test_the_statues_keep_their_creatures_and_the_floor_is_whole(tmp_path):
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS', '')
    if not romfs:
        pytest.skip("Let's Go's files are not here")
    out = str(tmp_path / 'o')
    os.makedirs(os.path.join(out, 'rooms'))
    run = R.RoomRun(romfs, out, PROTO, str(tmp_path / 'w'))
    entry = R.make_rooms(run, [next(r for r in run.rooms_data['rooms'] if r['map'] == ROOM)], log=lambda *_: None)['rooms'][ROOM]
    statue = entry['pieces']['statue']
    heights = [v['size'][1] for v in statue.get('fitted', [])] or [statue['size'][1]]
    assert min(heights) > 2.4, (heights, statue.get('source'))      # the pillar is 1.53 high, the creature's head 2.73
    loose = [e['source'].split(':')[1] for e in entry.get('extras', []) if 'statue_' in e['source']]
    assert 'statue_A000' not in loose, 'the taken pillar\'s creature does not stand loose as well'
    assert sorted(loose) in ([], ['statue_A001', 'statue_B001']), 'the other pair stands whole or not at all'
    assert len(entry['shell']['floor']['bare']) > 40      # the hole: the game lays its own tile there
