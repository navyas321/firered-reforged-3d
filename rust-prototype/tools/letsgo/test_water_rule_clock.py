"""water-pass-faster-2: the water step says where its minutes went, one line a rule, so a real Setup's log shows it. Made-up maps of letters.
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_water_rule_clock.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import step_clock  # noqa: E402


def test_each_lap_gives_its_rule_the_time_since_the_one_before():
    times = iter([10.0, 13.0, 14.0, 20.0])
    laps = step_clock.Laps(now=lambda: next(times))
    laps.lap('cuts')
    laps.lap('trees')
    laps.lap('cuts')
    assert laps.seconds == {'cuts': 9.0, 'trees': 1.0}


def test_a_pass_says_one_line_a_rule_the_longest_first():
    lines = step_clock.rule_lines('water: wet', [{'cuts': 30.0, 'trees': 90.0}, {'cuts': 90.0}], 0.0)
    began = step_clock.clock_text(0.0)
    assert lines == ['field clock: water: wet rule cuts began %s, 2.0 worker minutes over 2 map(s)' % began,
                     'field clock: water: wet rule trees began %s, 1.5 worker minutes over 1 map(s)' % began], lines
