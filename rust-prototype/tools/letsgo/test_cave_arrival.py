"""Cave floors registered by arrival (cave_arrival.py, D-890, D-892, D-895): the walk on made zones and maps (the logic), and the decoder on Let's Go's
real placement records when the files are there (FR3D_LETSGO_ROMFS)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cave_arrival as c  # noqa: E402


def warp(at, to, dest=(0, 0), source_index=0):
    return dict(at=list(at), map=to, to=list(dest), source_index=source_index)


def lg(at, to, arrive=(0.0, 0.0)):
    return dict(at=at, to=to, arrive=arrive, area='x')


def test_a_root_is_a_whole_cell_and_a_half():
    assert c.snap(-0.9) == -0.5 and c.snap(-1.4) == -1.5 and c.snap(18.0) == 18.5
    assert c._root((5, 6), (550.0, 650.0)) == (-0.5, -0.5)


def made():
    maps = {
        'a': dict(warps=[warp((5, 6), 'b', (3, 3)), warp((18, 37), 'out')]),
        'b': dict(warps=[warp((3, 3), 'a'), warp((9, 9), 'a')]),
        'out': dict(warps=[]),
    }
    zones = {
        'za': [lg((550.0, 650.0), 'zb', (400.0, 400.0)), lg((1890.0, 4000.0), 'zout')],
        'zb': [lg((350.0, 350.0), 'za'), lg((950.0, 950.0), 'za')],
        'zout': [lg((1890.0, 3850.0), 'za')],
    }
    rows = [dict(map='a', model='za_00'), dict(map='b', model='zb_00')]
    return zones, maps, rows, [dict(map='out', model='zout_00')]


def test_the_entrance_floor_takes_its_first_ladder_pair_and_the_door_agrees_and_the_next_floor_the_arrival_ladder():
    zones, maps, rows, other = made()
    roots = c.arrival_roots(zones, maps, rows, other, log=lambda m: None)
    assert roots['a'][:2] == (-0.5, -0.5)
    assert roots['b'][:2] == (-0.5, -0.5), "the arrival (400, 400) is next to the ladder at (350, 350): 3 - 3.5"


def test_a_warp_with_no_lets_go_ladder_is_skipped_and_said():
    zones, maps, rows, other = made()
    maps['a']['warps'].insert(0, warp((30, 30), 'b'))      # FireRed's first warp to b: Let's Go has no ladder on it
    said = []
    roots = c.arrival_roots(zones, maps, rows, other, log=said.append)
    assert roots['a'][:2] == (-0.5, -0.5)
    assert any("warp at [30, 30] to b skipped: no Let's Go ladder" in s or "warp at [30, 30] to b skipped" in s for s in said), said


def test_a_floor_no_warp_reaches_stops_with_a_named_error_and_the_placed_floors():
    zones, maps, rows, other = made()
    zones['za'] = [zones['za'][1]]                          # no Let's Go ladder of a leads to b at all
    with pytest.raises(c.CaveArrivalError) as e:
        c.arrival_roots(zones, maps, rows, other, log=lambda m: None)
    assert 'a' in str(e.value)


ROMFS = os.environ.get('FR3D_LETSGO_ROMFS')


@pytest.mark.skipif(not ROMFS, reason="Let's Go's files are not here")
def test_the_real_placement_records_give_mt_moon_1f_its_shipped_root():
    zw = c.zone_warps(ROMFS)
    assert sorted((round(w['at'][0]), round(w['at'][1])) for w in zw['r004d0101'] if w['to'] == 'r004d0102') == [(550, 650), (1950, 1450), (3145, 1650)]
