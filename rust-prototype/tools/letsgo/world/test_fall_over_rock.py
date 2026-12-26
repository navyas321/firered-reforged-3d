"""The ground under a fall is the place's own rock, never lawn: a cliff's wall material shows its grass when it lies level."""
import make_zone


def test_the_slope_under_a_fall_wears_the_mass_s_rock_not_the_cliff_wall():
    chosen = dict(wall='wall row', rock='rock row', ground='ground row')
    assert make_zone.wear_of(chosen, 'waterfall') == 'rock row'
    assert make_zone.wear_of(chosen, 'pit') == 'wall row'
    assert make_zone.wear_of(dict(wall='wall row', ground='ground row'), 'waterfall') == 'wall row'
