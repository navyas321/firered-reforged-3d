"""BUG-5e1a7c6a: the world's shipped figures were low: in 2.3.0's Setup 120 of 279 units held more than was reserved, so a first install,
which has only these figures, started more units than its memory held."""
import field_peaks
import par


def test_the_shipped_figures_hold_what_2_3_0_s_setup_measured():
    # two that Setup measured well over what was shipped (706 MB and 1.69 GB), and places the older run did not have
    for unit, held in (('gogo_play01', 1618907136), ('altering_cave', 2134241280)):
        assert field_peaks.WORLD[unit] >= held, unit
    assert 'bond_bridge' in field_peaks.WORLD and 'berry_forest' in field_peaks.WORLD


def test_the_gate_reserves_them_with_its_margin():
    gate = par.MemoryGate('world')
    assert gate.figure_for('world:gogo_play01') >= int(1618907136 * par.MARGIN)
