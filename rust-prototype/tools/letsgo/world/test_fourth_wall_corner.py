"""BUG-5e1a7c5d, second reader 12-31 12:46: in THREE ISLAND MART the side wall's lower material ends short of the wall's own end and the
dark showed in a slit up to the trim; in SILPH CO. the room's own top and the fourth wall's lay in one plane, a torn pale patch."""
import fourth_wall
from test_fourth_wall import _fourth, _model, _quad, _zone


def test_no_slit_where_a_material_of_the_side_wall_ends_short_of_the_wall():
    # the west wall's lower face stops at z 3.96; an upper band of another material reaches the wall's end, 4.0
    low = _quad([(1.0, 0, 3.96), (1.0, 0, 1), (1.0, 2, 1), (1.0, 2, 3.96)], (1, 0, 0))
    band = _quad([(1.0, 2, 4), (1.0, 2, 1), (1.0, 2.4, 1), (1.0, 2.4, 4)], (1, 0, 0))
    data = _model()
    from test_fourth_wall import _write
    parts = [('floor01', _quad([(1, 0, 4), (6, 0, 4), (6, 0, 1), (1, 0, 1)], (0, 1, 0))),
             ('wall01', low + _quad([(6.0, 0, 1), (6.0, 0, 4), (6.0, 2, 4), (6.0, 2, 1)], (-1, 0, 0)) + _quad([(1, 0, 1), (6, 0, 1), (6, 2, 1), (1, 2, 1)], (0, 0, 1))),
             ('wall02', band),
             ('bm_combg01_01', _quad([(-5, 2.4, 1), (0.5, 2.4, 1), (0.5, 2.4, -5), (-5, 2.4, -5)], (0, 1, 0)))]
    got = _fourth(fourth_wall.add(_write(parts), _zone()))
    west = [p for n, p, normal in got if n == 'wall01_fourthwall' and normal[0] > 0.9 and max(c[0] for c in p) <= 1.0 + 1e-4]
    assert west and min(c[2] for p in west for c in p) <= 3.96 + 1e-4, 'reaches back over the gap'
    assert all(c[0] <= 1.0 - 0.003 for p in west for c in p if c[2] < 4.0 - 1e-4), 'behind the wall there, so nothing flickers'


def test_the_room_s_own_top_and_the_fourth_wall_s_do_not_share_a_plane():
    post = [('wood02', _quad([(0.5, 2.0, 5), (1.2, 2.0, 5), (1.2, 2.0, 4), (0.5, 2.0, 4)], (0, 1, 0)))]
    got = _fourth(fourth_wall.add(_model(post), _zone()))
    tops = [p for n, p, normal in got if normal[1] > 0.9 and 'combg' not in n and min(c[1] for c in p) > 1.9]
    assert tops and all(c[1] < 2.0 - 0.002 for p in tops for c in p), tops
