"""The doorway RED stands in does not cut him (BUG-5e1a7c5d, CERULEAN HOUSE 1): he stands half a cell south of the fourth wall's line, the camera
looks over him from the north at play's pitch, and its sight to his cap (1.47, riding.rs RED_LINES) crosses the wall's line higher than he is."""
import math

import fourth_wall
from test_fourth_wall import _fourth, _model, _zone

PLAY_PITCH, CAP = 0.42, 1.47


def test_the_way_out_is_open_over_red_s_cap_as_the_camera_sees_him():
    seen_over = CAP + 0.5 * math.tan(PLAY_PITCH)
    got = _fourth(fourth_wall.add(_model(), _zone(doors=[(2, 4), (3, 4)])))
    over = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[2] < -0.9 and min(c[0] for c in p) >= 2 - 1e-4 and max(c[0] for c in p) <= 4 + 1e-4]
    assert over, 'the wall goes on above the doorway'
    assert min(c[1] for p in over for c in p) >= seen_over
