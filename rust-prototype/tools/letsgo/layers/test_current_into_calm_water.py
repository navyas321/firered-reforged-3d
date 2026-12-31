"""SEAFOAM B3F and B4F (the 12-31 world run's seven fault lines): FireRed's own currents end in calm water, where RED surfs on. That is
no dead end while the water leads to ground or a door."""
import acts
from test_acts import stream


def test_a_current_into_calm_water_that_leads_ashore_has_a_way_out():
    assert acts.current_faults(stream(["~~~~.", "#####"]), [[0, 0, "east"], [1, 0, "east"]]) == []
    assert acts.current_faults(stream(["~~~~~", "#####"], doors=[(4, 0)]), [[0, 0, "east"], [1, 0, "east"]]) == []


def test_calm_water_that_leads_nowhere_is_still_a_fault():
    assert acts.current_faults(stream(["~~~~", "####"]), [[0, 0, "east"], [1, 0, "east"]]) == ["a current ends with no way out at 1,0"]
    # the only ground lies back up the current
    assert acts.current_faults(stream([".~~~~", "#####"]), [[1, 0, "east"], [2, 0, "east"]]) == ["a current ends with no way out at 2,0"]
