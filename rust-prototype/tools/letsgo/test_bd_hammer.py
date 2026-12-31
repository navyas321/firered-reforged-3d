"""BUG-5e1a7bce (design/hammer-arm-light-cells-design-1231.md, half b): a quarter-turned sheet counts its cells from the far end only where
its curve falls. HAMMER ARM's burst is fat first and specks last; it ran backwards."""
from moves import bd_particles

def test_a_quarter_sheet_counts_from_its_far_end_only_where_its_curve_falls():
    def said(curve):
        e = dict(draw='stretched', unread=set())
        over = {'minMaxState': 1, 'scalar': 1.0, 'maxCurve': {'m_Curve': [{'time': t, 'value': v, 'inSlope': 0, 'outSlope': 0} for t, v in curve]}}
        bd_particles.sheet_said(e, {'tilesX': 8, 'tilesY': 1, 'frameOverTime': over}, (64, 512))
        assert e['quarter'] and e['sheet'] == [1, 8]
        return e
    assert said([(0, 1), (1, 0)])['reversed']
    assert not said([(0, 0), (1, 1)]).get('reversed'), 'HAMMER ARM: fat first, specks last'


def test_a_sheet_settled_by_its_picture_s_other_users_counts_the_same_way():
    def settled(frames_at):
        picture = dict(file='p', across=8, down=1, **({'frames_at': frames_at} if frames_at else {}))
        e = dict(grid_of=('p', 8, 1), picture=picture, unread=['sheet grid'])
        bd_particles.settle({'f': [e]}, {('p', 8): {(1, 8)}})
        assert e['picture']['quarter']
        return e['picture'].get('reversed')
    assert settled([[0, 1], [1, 0]]) and not settled(None) and not settled([[0, 0], [1, 1]])


def test_the_renderer_s_flip_says_nothing_about_the_order():
    """FORCE PALM's `srash` rises with a flip of 0 and plays forward; THROAT CHOP's `bashi` falls with a flip of 0 and runs back."""
    def said(curve):
        e = dict(draw='stretched', unread=set())
        over = {'minMaxState': 1, 'scalar': 1.0, 'maxCurve': {'m_Curve': [{'time': t, 'value': v, 'inSlope': 0, 'outSlope': 0} for t, v in curve]}}
        bd_particles.renderer_said(e, {'m_RenderMode': 1, 'm_Flip': {'x': 0, 'y': 0, 'z': 0}})
        bd_particles.sheet_said(e, {'tilesX': 4, 'tilesY': 1, 'frameOverTime': over}, (64, 256))
        return bool(e.get('reversed'))
    assert not said([(0, 0), (1, 1)])
    assert said([(0, 1), (1, 0)])
