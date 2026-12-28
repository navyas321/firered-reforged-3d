"""A Pokemon out of its ball lands (card send-out-landing): the full landing (from the air to its waiting pose) is kept as `Land`: a kind that
jumps has ba01_landC01, one that flies ba01_land01; the two half landings are not it. All names made up."""
import import_letsgo_pokemon as lp


def clips(*names):
    return lp.clips_from_named({n: n for n in ('ba10_waitA01',) + names})


def test_a_jumping_kind_keeps_its_full_landing_and_a_flying_one_its_landing():
    assert clips('ba01_jump01', 'ba01_landA01', 'ba01_landB01', 'ba01_landC01')['Land'] == 'ba01_landC01'
    assert clips('ba01_land01')['Land'] == 'ba01_land01'


def test_a_kind_with_no_landing_has_no_land_clip():
    assert 'Land' not in clips('ba01_landA01')
