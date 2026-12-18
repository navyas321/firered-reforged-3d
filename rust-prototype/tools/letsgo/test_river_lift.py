"""BUG-18d92d0a: a river_* water file lifts with its bank, ONE value, up as well as down; a sea_* file keeps area_sea_lift's rule (never up).
Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_river_lift.py"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as field  # noqa: E402


def test_a_river_lifts_by_one_value_the_mean_of_its_rim():
    rim = [8.92, 8.90, 8.94, 8.92]
    up = field.river_bank_lift('river_area04_00', rim)
    assert abs(up - 8.92) < 1e-9
    # one number for the whole file: every vertex of the sheet moves by it, so a flat sheet stays flat
    sheet = [(-0.5 + up) for _ in range(10)]
    assert max(sheet) - min(sheet) == 0.0


def test_a_river_goes_down_with_its_bank_too_and_a_sea_still_never_goes_up():
    assert field.river_bank_lift('river_area04_00', [-1.0, -2.0]) == -1.5
    assert field.river_bank_lift('sea_00', [8.92]) is None
    assert field.river_bank_lift('river_area04_00', []) is None
    # the sea's rule (SF-9h, the plateau rule): water that goes on across a border never lifts; only inner water (a lake on a plateau) rises with its model
    assert field.area_sea_lift(8.92, sea=True) == 0.0 and field.area_sea_lift(-2.15, sea=True) == 0.0 and field.area_sea_lift(-2.15) == 0.0 and field.area_sea_lift(8.92) == 8.92


def test_the_bed_lands_one_and_a_half_under_the_sheet_and_at_the_piers_feet():
    # Let's Go's own river model: its sheet -0.5, its bed and the land model's cliff and pier feet -2.0; the bank 0.0 rose 8.92
    up = field.river_bank_lift('river_area04_00', [8.92] * 6)
    sheet, bed, bank = -0.5 + up, -2.0 + up, 0.0 + up
    assert abs((sheet - bed) - 1.5) < 0.05
    assert abs(bed - 6.92) < 0.05 and abs(bank - sheet - 0.5) < 0.05


def test_the_water_file_loop_uses_the_river_lift_and_gives_a_river_no_seam_band():
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    assert 'river_up = river_bank_lift(name,' in src and 'down = river_up' in src
    # SF-9h took the sea's seam band out altogether: no water file is bent at a seam, so a river has none either
    assert 'def sea_band' not in src and 'sea_band = None' in src
