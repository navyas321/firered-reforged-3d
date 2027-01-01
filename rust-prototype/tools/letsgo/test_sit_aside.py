"""A chair loop that holds its waist aside of the model's own axis (BUG-5e1a7c80: LORELEI's chair's back went through her): the
importer writes by how much, for such a loop alone."""
import ride_rule


def loop(*waists):
    return dict(frames=len(waists), bones={ride_rule.SEAT_BONE: dict(trans=[[i, list(w)] for i, w in enumerate(waists)])})


def test_a_waist_held_aside_and_back_is_written_in_metres():
    assert ride_rule.waist_aside(loop((-9.5, 117.3, -20.9), (-9.5, 117.3, -20.9))) == [-0.095, -0.209]


def test_a_common_loop_s_small_lean_is_not():
    for x, z in ((0, -1.2), (0, 6.9), (0, 8.8)):      # the other 71: most, the miniskirt, the heavy man
        assert ride_rule.waist_aside(loop((x, 58.0, z))) is None
