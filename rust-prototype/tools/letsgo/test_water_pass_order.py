"""water-pass-order: par.run_ordered(longest_first=figure) hands the units to the workers by a figure, the largest first, and still returns the
results in the units' own order; the water pass's figure is the bytes of the files a map's rules read.
usage: python -I -m pytest -q test_water_pass_order.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import par  # noqa: E402
import import_letsgo_field as field  # noqa: E402

UNITS = [[1], [1] * 7, [1] * 3, [1] * 7, [], [1] * 5]      # the figure of each is its length; `len` is a function a worker can import


def test_the_units_are_handed_out_largest_first_and_the_results_come_back_in_their_own_order():
    for n in (1, 3):
        handed, ended = [], []
        got = par.run_ordered(len, UNITS, n=n, started=lambda i, u: handed.append((i, len(u))), finished=lambda i, u, r: ended.append(i), longest_first=len)
        assert got == [1, 7, 3, 7, 0, 5], n
        assert [size for _, size in handed] == [7, 7, 5, 3, 1, 0], 'largest first, equal ones in the units\' order'
        assert [i for i, _ in handed] == [0, 1, 2, 3, 4, 5], 'the place in the order handed out'
        assert sorted(ended) == [0, 1, 2, 3, 4, 5]


def test_without_a_figure_the_order_is_as_it_was():
    handed = []
    assert par.run_ordered(len, UNITS, n=1, started=lambda i, u: handed.append(len(u))) == [1, 7, 3, 7, 0, 5]
    assert handed == [1, 7, 3, 7, 0, 5]


def test_the_water_passes_figure_is_the_bytes_of_the_files_the_rules_read_not_the_ones_they_write(tmp_path):
    for name, size in (('a_ground.glb', 1000), ('a_2.glb', 300), ('a_bed.glb', 50000), ('a_bank.glb', 50000), ('a_foam.glb', 50000), ('a_skirt.glb', 50000)):
        (tmp_path / name).write_bytes(b'x' * size)
    entry = {'scenes': [{'path': 'letsgo/' + n} for n in ('a_ground.glb', 'a_2.glb', 'a_bed.glb', 'a_bank.glb', 'a_foam.glb', 'a_skirt.glb', 'a_gone.glb')]}
    assert field.water_pass_size(str(tmp_path), entry) == 1300
    assert field.water_pass_size(str(tmp_path), {}) == 0
