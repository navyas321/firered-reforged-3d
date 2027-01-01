"""FireRed's ledge where the ground is flat on both sides still wears its lip (BUG-5e1a7c73): SIX ISLAND's ledge between the Center and the
Mart lies under trees, so no walk above it was raised, and nothing at all was drawn on its cells."""
import make_zone


def zone(**more):
    return dict(dict(zone='six', kind='town', cells=['######', '#vv^<#', '......'], heights=[[81] * 6, [81] * 6, [81] * 6]), **more)


def test_a_ledge_with_no_lower_ground_beyond_it_is_asked_for_its_lip():
    assert make_zone.flat_ledges(zone(), []) == [dict(cell=[1, 1], way='south'), dict(cell=[2, 1], way='south'),
                                                 dict(cell=[3, 1], way='north'), dict(cell=[4, 1], way='west')]


def test_a_ledge_the_ground_itself_steps_down_at_asks_for_none():
    stepped = zone(cells=['......', '.vv...', '......'], heights=[[131] * 6, [131] * 6, [81] * 6])
    assert make_zone.flat_ledges(stepped, []) == []


def test_let_s_go_s_own_place_draws_its_own_and_a_made_ledge_is_asked_once():
    assert make_zone.flat_ledges(zone(source={'zone': 't001'}), []) == []
    # (a cave's flat ledge was left out as 'drawing its own', and nothing was drawn: TANOBY KEY, RUBY PATH B3F)
    assert [r['cell'] for r in make_zone.flat_ledges(zone(kind='cave'), [])] == [[1, 1], [2, 1], [3, 1], [4, 1]]
    assert make_zone.flat_ledges(zone(kind='room'), []) == []
    assert [r['cell'] for r in make_zone.flat_ledges(zone(), [dict(cell=[1, 1], way='south')])] == [[2, 1], [3, 1], [4, 1]]
