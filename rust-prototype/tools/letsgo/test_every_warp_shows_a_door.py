"""harbour-houses-no-door: every house whose FireRed cell is a warp shows a door on that cell. A made-up map with each kind of outdoor warp: a front door
(its own building's), a ferry house one walks south into, and one whose way out is south. Only a house standing with its back to the way in needs
the opening."""
import import_letsgo_field as ilf

#        0123456
ROWS = ['XXX....',
        'XXX....',      # the house with a front door at (1, 1): a warp on its own wall
        '.......',
        '...XXX.',      # the ferry house's way in is (4, 2), walked south into the house below
        '...XXX.']
ARROW_SOUTH = next(b for b, side in ilf.world_fit.ARROW_WARPS.items() if side == 'down')


def made_map():
    w = len(ROWS[0])
    behaviours = [0] * (w * len(ROWS))
    behaviours[2 * w + 4] = ARROW_SOUTH
    return dict(id='made_up_isle', tiles=ROWS, behaviors=behaviours, cells=[0] * len(behaviours),
                warps=[dict(at=[1, 1], map='made_up_house'), dict(at=[4, 2], map='made_up_harbor')])


def test_every_warp_shows_a_door_on_its_cell():
    fm = made_map()
    front, ferry = dict(at=[1, 1], cells=[[1, 1]]), dict(at=[4, 2], cells=[[4, 2]])
    assert ilf.way_out_side(fm, ferry) == 'up'
    # the ferry house is Let's Go's, which opens south: its door is on the far side, so its back takes the opening
    assert ilf.turned_away(fm, ferry, dict(opening='down'))
    assert ilf.back_opening(fm, ferry)['side'] == 'down' and ilf.back_opening(fm, ferry)['cell'] == (4, 2)
    # a house whose own door faces the way out shows it already, and no other warp is a ferry house's
    assert not ilf.turned_away(fm, ferry, dict(opening='up'))
    assert not ilf.turned_away(fm, front, dict(opening='down'))
