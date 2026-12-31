"""A made cave's wall tops are as light against its floor as FireRed draws them (BUG-5e1a7c4c: ALTERING CAVE's stood at 0.6 of the floor
where FireRed's are 1.22). `cave_top_ratio` is that figure for each added cave, read from FireRed's own drawing of the place (the median of
the rock's tops over the median of the walked floor)."""
import json

import make_zone


def table():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        return json.load(f)['cave_top_ratio']


def test_the_table_has_fire_red_s_own_figure_for_the_caves():
    assert (table()['altering_cave'], table()['tanoby_key']) == (1.22, 0.72)
    assert len(table()) == 68 and all(0.3 <= v <= 1.4 for v in table().values())


def test_the_gain_takes_the_top_s_picture_to_fire_red_s_ratio_over_the_floor_s():
    gain = make_zone.top_gain(1.22, floor=(150, 150, 150), top=(80, 80, 80))
    assert abs(80 * gain / 150 - 1.22) < 1e-6
    assert make_zone.top_gain(1.0, floor=(100, 100, 100), top=(0, 0, 0)) == 1      # a black picture is left as it is
