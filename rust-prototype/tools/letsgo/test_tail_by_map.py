"""tail-by-map (design piece 9): the rule for when a map's water tail may start, on three made-up maps in a row: a - b - c, with one
water body over b and c. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_tail_by_map.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tail_by_map  # noqa: E402

NEAR = {'a': {'b'}, 'b': {'a', 'c'}, 'c': {'b'}}


def test_a_map_starts_when_it_and_its_neighbours_are_whole_not_when_all_maps_are():
    tail = tail_by_map.Tail('abc', NEAR, [{'b', 'c'}])
    assert tail.whole('a') == []
    assert tail.whole('b') == [('A', 'a')], 'c is still being made: a does not wait for it'
    assert tail.whole('c') == [('A', 'b'), ('A', 'c')]


def test_the_wet_rules_wait_for_the_neighbours_first_part_and_for_the_level():
    tail = tail_by_map.Tail('abc', NEAR, [{'b', 'c'}])
    for m in 'abc':
        tail.whole(m)
    assert tail.done(('A', 'a')) == []
    assert tail.done(('A', 'b')) == [], 'a reads b, whose water is one body with c: not levelled yet'
    assert tail.done(('A', 'c')) == [('L', 0)]
    assert tail.done(('L', 0)) == [('C', 'a'), ('C', 'b'), ('C', 'c')]


def test_a_map_the_run_does_not_make_holds_nothing_back_and_has_no_tail():
    tail = tail_by_map.Tail('a', NEAR, [{'b', 'c'}])
    assert tail.whole('a') == [('A', 'a')]
    assert tail.done(('A', 'a')) == [('C', 'a')]


def test_no_wet_rules_before_the_map_that_gives_the_sea_foam_is_whole():
    tail = tail_by_map.Tail('abc', {}, donors=['c'])
    assert tail.whole('a') == [('A', 'a')]
    assert tail.done(('A', 'a')) == []
    assert ('C', 'a') in tail.whole('c')
