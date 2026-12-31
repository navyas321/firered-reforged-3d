"""BUG-5e1a7c3d, second reader 12-31 13:38: SILPH 1F's receptionist, who stands in FireRed, was laid on a seated man's place of Let's
Go's and stood sunk in his bench. Nobody who stands is laid on a seat place; behind a counter she stands behind ours."""
import anchors

# a counter along row 2 (x 0..3), a floor under it, a bench at (6, 1) with Let's Go's sitter and counter before it
GRID = ['#######', '......#', '####.##', '.......']
NPC = dict(local_id=1, at=[1, 1], graphics='OBJ_EVENT_GFX_WORKER_F')


def _place(npc):
    width, height = 7, 4
    behaviors = [0] * (width * height)
    for x in range(4):
        behaviors[2 * width + x] = anchors.COUNTER
    return dict(id='made', tiles=[[0] * width for _ in range(height)], behaviors=behaviors, cells=[0] * (width * height), npcs=[npc])


def test_nobody_who_stands_is_laid_on_a_seat_place():
    cells = {'npc:1': (3, 1)}
    spots = [dict(id='sitter', kind='person', cell=[3, 1], facing='south', pose='chairwait01'), dict(id='stander', kind='person', cell=[5, 3])]
    furniture = [dict(name='obj/bm_counter02_1/counter02_1', cells=[[0, 2], [1, 2], [2, 2], [3, 2]])]
    walked = {(x, 3) for x in range(7)}
    served = anchors.across_counters(_place(NPC), cells, spots, walked, GRID, furniture, set(walked))
    assert served == {'npc:1': 'south'} and cells['npc:1'] != (3, 1) and cells['npc:1'][1] == 1, (served, cells)
