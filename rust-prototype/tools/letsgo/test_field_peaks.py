"""setup-speed / first install (12-21): a first install keeps no figure, so the field gate reserved "the largest map measured so far" for one it had not made yet: early
on that was route21_north's 2.7 GB, while route23 takes 6.1 GB, and two large maps could start side by side on a 16 GB PC. Setup now ships each map's peak of the
last whole import (field_peaks.py) as its start figure."""
import os

import par

GB = 1 << 30


class Held:
    def __init__(self, now, peak):
        self.now, self.peak = now, peak

    def read(self):
        return self.now, self.peak


def gate(monkeypatch, share, tmp_path=None):
    monkeypatch.setenv('FR3D_IMPORT_MEMORY', str(int(share)))
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)
    if tmp_path is None:
        monkeypatch.delenv(par.FIGURE_FILE_ENV, raising=False)
    else:
        monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / 'field.txt'))
    return par.MemoryGate('field-parts')


def beside(g, running, asked, held=1 * GB):
    return g.may_start(1, [Held(held, held)], free=64 * GB, figure=g.figure_for(asked), running_figures=[g.figure_for(running)], paired=True)


def test_with_no_kept_file_two_large_maps_do_not_start_side_by_side_in_a_16_gb_pcs_share(monkeypatch):
    g = gate(monkeypatch, 10 * GB * 0.65)      # a 16 GB PC with 10 GB free: the field's share
    assert not g.measured and not g.kept
    assert not beside(g, 'celadon', 'route23') and not beside(g, 'route23', 'saffron')
    g.measure(2_685_423_616, unit='route21_north')      # the first map read: the others are not thought as small as it
    assert not beside(g, 'celadon', 'route23'), 'two large maps are still two large maps'
    assert beside(gate(monkeypatch, 40 * GB), 'celadon', 'route23'), 'a large PC starts them together from the first second'


def test_the_shipped_figures_are_the_last_imports_own_lines(monkeypatch):
    import field_peaks
    assert len(field_peaks.PEAKS) == 156
    assert field_peaks.PEAKS['route23'] == 6148087808 == max(field_peaks.PEAKS.values())      # "field memory: route23 6148087808 bytes at most"
    assert field_peaks.PEAKS['route21_north'] == 2685423616
    g = gate(monkeypatch, 40 * GB)
    assert g.figure_for('route23') == int(6148087808 * par.MARGIN)
    assert g.figure_for('a_map_made_later') is None, 'before anything is measured a map nothing is known of runs alone, as before'
    assert not beside(g, 'route23', 'a_map_made_later')
    g.measure(2_685_423_616, unit='route21_north')
    assert g.figure_for('a_map_made_later') == int(6148087808 * par.MARGIN), 'then it is taken for the largest shipped, not for the one measured'
    assert par.MemoryGate().figure_for('route23') is None and par.MemoryGate('walls').figure_for('route23') is None, 'the field parts only'


def test_what_this_pc_measured_stands_before_the_shipped_figure_and_only_that_is_kept(monkeypatch, tmp_path):
    g = gate(monkeypatch, 40 * GB, tmp_path)
    g.measure(3 * GB, unit='route23')
    assert g.figure_for('route23') == int(3 * GB * par.MARGIN)
    assert par.read_units(g.kept_file) == {'route23': 3 * GB}


def one(unit):
    return unit


def test_a_named_unit_says_its_peak_in_the_log_so_the_next_figures_can_be_taken_from_it(capfd):
    par.run_ordered(one, [1, 2, 3], n=2, memory=True, unit_key=lambda u: 'wet:map%d' % u)
    said = sorted(l.split()[2] for l in capfd.readouterr().out.splitlines() if l.startswith('unit memory: '))
    assert said == ['wet:map1', 'wet:map2', 'wet:map3']


def test_the_rooms_gate_starts_from_a_room_workers_measured_peak_not_from_the_first_small_room(monkeypatch, tmp_path):
    """A room worker grows to 1.65 GB; the first room holds 0.75 GB, and the gate started four workers on a 3 GB share by that."""
    import par
    monkeypatch.setenv(par.FIGURE_FILE_ENV, str(tmp_path / 'figure.txt'))
    monkeypatch.setenv('FR3D_IMPORT_MEMORY', str(3 * 1024 ** 3))
    monkeypatch.delenv('FR3D_IMPORT_MEMORY_FILE', raising=False)

    class Worker:
        def read(self):
            return 750_000_000, 750_000_000

    gate = par.MemoryGate('rooms')
    gate.measure(750_000_000)      # the first room of a run
    assert not gate.may_start(1, [Worker()], free=10 * 1024 ** 3), 'a second room of 1.65 GB does not fit a 3 GB share'
    assert gate.may_start(1, [Worker()], free=20 * 1024 ** 3) is False
    monkeypatch.setenv('FR3D_IMPORT_MEMORY', str(6 * 1024 ** 3))
    assert par.MemoryGate('rooms').may_start(1, [Worker()], free=10 * 1024 ** 3)


def test_the_maps_the_follow_of_12_22_found_larger_have_their_wet_and_borders_figures():
    """WET and BORDERS had been taken with the parse cache of that hour: four maps had none, and Route 2's passes held 1.25 and 1.5 GB more."""
    import field_peaks
    for m in ('route2', 'pewter', 'lavender', 'route7'):
        assert m in field_peaks.WET and m in field_peaks.BORDERS, m
