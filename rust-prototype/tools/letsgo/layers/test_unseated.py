"""One FireRed seats sits only where there is a seat (BUG-5e1a7c80): the Fan Club's woman on made (9,2) is on Let's Go's spot of one who
stands, with no chair or sofa on her cell, and the game sat her on the air."""
import plan

ZONE = dict(furniture=[dict(name='t006r0101_obj/bm_sofa03_1/sofa03_01', cells=[[6, 2], [7, 2]]), dict(name='t006r0101_obj/bm_shelf06_1', cells=[[9, 2]])],
            spots=[dict(id='stands', cell=[9, 2]), dict(id='on_sofa', cell=[7, 2], pose='chairwait01'), dict(id='by_sofa', cell=[6, 2])])


def test_one_on_a_standing_spot_with_no_seat_under_him_stands():
    cells = {'npc:2': (9, 2), 'npc:6': (7, 2), 'npc:7': (6, 2), 'npc:8': (1, 1)}
    spots = {'npc:2': 'stands', 'npc:6': 'on_sofa', 'npc:7': 'by_sofa'}
    assert plan.unseated(cells, spots, ZONE) == ['npc:2']      # the sofa's chair pose and a sofa's cell keep theirs; one with no spot is left
