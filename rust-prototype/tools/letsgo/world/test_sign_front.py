"""A Mart's own sign answers on the Mart's front: where Let's Go's building is narrower than FireRed's, the board stands there, and no hedge
grows round it (BUG-5e1a7c73: SIX ISLAND (18,11) was a notice inside a round bush)."""
import make_zone

ZONE = dict(zone='six', kind='town', cells=['####', '.##.'], walls=['hhhh', ' hh '], spots=[], furniture=[], doors=[])


def test_the_cell_of_a_board_on_a_building_s_front_wears_no_hedge():
    asked = [('act', dict(cell=[1, 1], behavior=0x88)), ('act', dict(cell=[2, 1], behavior=0x88))]
    assert make_zone.boards_on_fronts(ZONE, asked) == {(1, 1)}      # one board for a sign two cells wide: the other cell keeps its hedge


def test_a_shelf_or_a_sign_in_the_open_takes_no_cell_from_the_hedge():
    assert make_zone.boards_on_fronts(ZONE, [('act', dict(cell=[1, 1], behavior=0x89))]) == set()
    assert make_zone.boards_on_fronts(dict(ZONE, walls=['    ', '    ']), [('act', dict(cell=[1, 1], behavior=0x88))]) == set()
