"""The steps after the last map say a line per map that Setup's log shows (lines starting "field: ").

A 1.1.0 release test printed nothing Setup logs for 1461 s after its last map (the water pass over every map; its lines are not "field: " lines),
so a working Setup looked stuck. Each end step now prints `field: <step> <map> (n of N)` as each map begins, the water pass also how long a map took.
Run over the made-up maps of test_made_maps_passes (the passes themselves stood in for): the lines are the steps' own.
"""
import io
import os
import re
import sys
import tempfile
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402
import test_field_cascade as c  # noqa: E402
import test_made_maps_passes as t  # noqa: E402

FIELD = re.compile(r'^field: (walls|wet rules|borders) (\S+) \((\d+) of (\d+)\)$')


def said(step):
    """What the step prints over every map of the made-up base, as the lines Setup's progress reads."""
    with c.MadeUpTable() as maps, tempfile.TemporaryDirectory() as out, t.Passes():
        c.base_folder(out, maps)
        buffer = io.StringIO()
        os.environ.pop('FR3D_LETSGO_FIELD_BASE', None)
        with redirect_stdout(buffer):
            step(out)
    return buffer.getvalue().splitlines()


def test_the_walls_step_says_each_map_as_it_begins():
    lines = said(lambda out: f.write_walls(out, None, log=lambda *a: None))
    walls = [FIELD.match(l) for l in lines if l.startswith('field: walls ')]
    assert walls and all(walls), lines
    assert [int(m.group(3)) for m in walls] == list(range(1, len(walls) + 1))
    assert {int(m.group(4)) for m in walls} == {len(walls)}


def test_the_water_pass_says_each_map_as_it_begins_and_how_long_it_took():
    lines = said(lambda out: f.water_pass(out, log=lambda *a: None))
    begins = [FIELD.match(l) for l in lines if l.startswith('field: wet rules ') and ' took ' not in l]
    took = [l for l in lines if re.match(r'^field: wet rules \S+ took [\d.]+ s$', l)]
    assert begins and all(begins), lines
    assert len(took) == len(begins), lines
    assert [m.group(2) for m in begins] == [re.match(r'field: wet rules (\S+) took', l).group(1) for l in took]


def test_the_border_pass_says_each_map_as_it_begins():
    lines = said(lambda out: f.water_pass(out, log=lambda *a: None))
    borders = [FIELD.match(l) for l in lines if l.startswith('field: borders ')]
    assert borders and all(borders), lines
    assert sorted(int(m.group(3)) for m in borders) == list(range(1, len(borders) + 1))
    assert {int(m.group(4)) for m in borders} == {len(borders)}
    first_wet = next(i for i, l in enumerate(lines) if l.startswith('field: wet rules '))
    assert all(i < first_wet for i, l in enumerate(lines) if l.startswith('field: borders ')), 'the border pass is the water pass\'s first step'


def test_a_part_of_a_whole_run_says_nothing_its_parent_does():
    os.environ['FR3D_LETSGO_FIELD_BASE'] = '3'
    try:
        buffer = io.StringIO()
        with redirect_stdout(buffer):
            f.end_step_line('field: walls x (1 of 1)')
        assert buffer.getvalue() == ''
    finally:
        os.environ.pop('FR3D_LETSGO_FIELD_BASE', None)


def test_the_lines_are_not_the_ones_the_parent_numbers_as_areas():
    import field_parts
    for line in ('field: walls route1 (3 of 90)', 'field: wet rules route1 (3 of 90)', 'field: wet rules route1 took 12.5 s', 'field: borders route1 (3 of 90)'):
        assert not field_parts.FIELD_LINE.match(line), line
