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


def ladders(maps):
    """Each made map is 40 x 40 with MB_LADDER on the cell of every warp to another of the made floors."""
    for m, fm in maps.items():
        fm['tiles'] = ['.' * 40] * 40
        fm['behaviors'] = [0] * 1600
        for w in fm['warps']:
            if w['map'] in ('a', 'b') and w['map'] != m:
                fm['behaviors'][w['at'][1] * 40 + w['at'][0]] = c.MB_LADDER


def made():
    maps = {
        'a': dict(warps=[warp((5, 6), 'b', (3, 3)), warp((18, 37), 'out')]),
        'b': dict(warps=[warp((3, 3), 'a'), warp((9, 9), 'a')]),
        'out': dict(warps=[]),
    }
    zones = {
        'za': [lg((550.0, 650.0), 'zb', (400.0, 400.0)), lg((1890.0, 4000.0), 'zout')],
        'zb': [lg((350.0, 350.0), 'za'), lg((950.0, 950.0), 'za')],
        'zout': [lg((1890.0, 3850.0), 'za', (1890.0, 3900.0))],
    }
    rows = [dict(map='a', model='za_00'), dict(map='b', model='zb_00')]
    ladders(maps)
    return zones, maps, rows, [dict(map='out', model='zout_00')]


def test_the_entrance_floor_takes_its_first_ladder_pair_and_the_door_agrees_and_the_next_floor_the_arrival_ladder():
    zones, maps, rows, other = made()
    roots = c.arrival_roots(zones, maps, rows, other, log=lambda m: None)
    assert roots['a'][:2] == (-0.5, -0.5)
    assert roots['b'][:2] == (-0.5, -0.5), "the arrival (400, 400) is next to the ladder at (350, 350): 3 - 3.5"


def test_a_warp_with_no_lets_go_ladder_is_skipped_and_said_once():
    zones, maps, rows, other = made()
    maps['a']['warps'].insert(0, warp((30, 30), 'b', (3, 3)))      # FireRed's first warp to b: Let's Go has no ladder on it
    ladders(maps)
    said = []
    roots = c.arrival_roots(zones, maps, rows, other, log=said.append)
    assert roots['a'][:2] == (-0.5, -0.5)
    assert said == ["a: warp at [30, 30] to b skipped: 0 root(s) agree with the door's x [-0.5] (its pairs give [(24.5, 23.5)])"]


def test_a_floor_no_warp_reaches_stops_with_a_named_error_and_the_placed_floors():
    zones, maps, rows, other = made()
    zones['za'] = [lg((550.0, 650.0), 'zelsewhere'), zones['za'][1]]                          # no Let's Go ladder of a leads to b at all
    with pytest.raises(c.CaveArrivalError) as e:
        c.arrival_roots(zones, maps, rows, other, log=lambda m: None)
    assert str(e.value) == "a: no ladder warp of the floor has a Let's Go ladder that gives one root agreeing with the door's x [-0.5]"
    assert e.value.roots is None


def test_beside_is_the_cell_and_the_eight_round_it():
    assert c.beside((350.0, 350.0), (400.0, 400.0)) and c.beside((350.0, 350.0), (250.0, 450.0))
    assert not c.beside((350.0, 350.0), (560.0, 400.0)), "two cells away along x"


def test_two_ladders_beside_the_arrival_point_is_no_pair_and_said():
    zones, maps, rows, other = made()
    zones['zb'].append(lg((450.0, 450.0), 'za'))           # a second Let's Go ladder to a, in the cell beside the arrival (400, 400)
    ladders(maps)
    said = []
    with pytest.raises(c.CaveArrivalError):
        c.arrival_roots(zones, maps, rows, other, log=said.append)
    assert any("skipped: 2 Let's Go ladders on or beside the cell of its arrival point" in m for m in said), said


def test_the_door_exit_is_the_one_beyond_the_arrival_point_in_its_column_on_the_outer_side():
    floor = [lg((100.0, 100.0), 'x'), lg((1000.0, 300.0), 'x'), lg((1890.0, 4000.0), 'o'), lg((1890.0, 4300.0), 'o'), lg((900.0, 4100.0), 'o')]
    exits = [floor[2], floor[3], floor[4]]
    assert c.door_exits(exits, floor, (1890.0, 3900.0)) == [floor[2], floor[3]], "two exits beyond the arrival in its column: the caller skips the pairing"
    assert c.door_exits(exits[:1], floor, (1890.0, 3900.0)) == [floor[2]]
    assert c.door_exits(exits[:1], floor, (1890.0, 4200.0)) == [], "an exit on the inner side of the arrival is none"


ROMFS = os.environ.get('FR3D_LETSGO_ROMFS')


@pytest.mark.skipif(not ROMFS, reason="Let's Go's files are not here")
def test_the_real_placement_records_give_mt_moon_1f_its_shipped_root():
    zw = c.zone_warps(ROMFS)
    assert sorted((round(w['at'][0]), round(w['at'][1])) for w in zw['r004d0101'] if w['to'] == 'r004d0102') == [(550, 650), (1950, 1450), (3145, 1650)]


def test_g4_a_ladder_that_left_its_opening_is_listed_and_only_those():
    """G4 under D-890: an opening is one run of hole samples; a ladder is in it when its cell or one of the eight round it lies in the run; a ladder moved
    onto a warp cell outside the run has left it; the importer's list must hold exactly the ladders that left, per floor."""
    import area_rules as a
    holes = [[False] * 8 for _ in range(8)]
    for j in (2, 3):
        for i in (2, 3):
            holes[j][i] = True           # one opening, res 1: cells (2,2) (3,2) (2,3) (3,3)
    runs = a.hole_sample_runs(holes, 1)
    assert runs == [{(2, 2), (3, 2), (2, 3), (3, 3)}]
    op = lambda foot: a.opening_samples(foot, runs, 1)
    assert not a.left_its_opening(op((2.2, 2.1)), (3, 3), 1)        # moved inside the same opening
    assert a.left_its_opening(op((2.2, 2.1)), (6, 6), 1)            # moved away
    assert not a.left_its_opening(op((6.0, 6.0)), (1, 1), 1)        # set in no opening: has left none
    listed = dict(checked=True, left=[dict(floor='f', warp=[6, 6], way='down', moved=5.1)])
    a.check_left_openings('f', [dict(floor='f', warp=[6, 6], way='down', moved=5.1)], listed)
    a.check_left_openings('other', [], listed)
    with pytest.raises(a.LadderOpeningError):
        a.check_left_openings('f', [], listed)                     # a listed ladder that stayed
    with pytest.raises(a.LadderOpeningError):
        a.check_left_openings('f', [dict(floor='f', warp=[6, 6], way='down', moved=5.1), dict(floor='f', warp=[1, 1], way='up', moved=2.0)], listed)
    a.check_left_openings('f', [dict(floor='f', warp=[1, 1], way='up', moved=2.0)], dict(checked=False, left=[]))
