"""A fall's cells are the zone's water: the ground under it is a bed and wears what a pool's bed wears, never rock or wall (both read as
a cliff, and the fall as that cliff with nothing on it)."""
import make_zone


def test_the_ground_under_a_fall_wears_the_pool_bed_s_row_never_rock_or_wall():
    chosen = dict(wall='wall row', rock='rock row', ground='ground row')
    assert make_zone.wear_of(chosen, 'waterfall') == make_zone.wear_of(chosen, 'bed') == 'ground row'
    assert make_zone.wear_of(dict(chosen, bed='bed row'), 'waterfall') == 'bed row'
    assert make_zone.wear_of(chosen, 'pit') == 'wall row'
