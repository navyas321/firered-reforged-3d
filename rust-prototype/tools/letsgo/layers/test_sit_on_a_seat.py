"""BUG-5e1a7c80, the rest: a person sits only where a seat stands under him. FireRed's sitters with no spot of Let's Go's were sat by
the metatile alone, on bare floor in a room drawn without that chair."""
import plan

ZONE = dict(furniture=[dict(name='room/bm_chair02_1', cells=[[4, 4]])],
            spots=[dict(id='chair', cell=[9, 9], pose='chairwait01')])
ADDED = dict(spots=[])      # an added room lists no furniture: its chairs are dress.json's rows


def test_a_sitter_with_no_spot_and_no_seat_under_him_stands():
    cells = {'npc:1': (4, 4), 'npc:2': (4, 3), 'npc:3': (9, 9)}
    assert plan.unseated(cells, {'npc:3': 'chair'}, ZONE, ['npc:1', 'npc:2', 'npc:3'], set()) == ['npc:2']


def test_an_added_rooms_own_chair_is_a_seat():
    cells = {'npc:1': (4, 4), 'npc:2': (7, 3)}
    assert plan.unseated(cells, {}, ADDED, ['npc:1', 'npc:2'], {(4, 4)}) == ['npc:2']
