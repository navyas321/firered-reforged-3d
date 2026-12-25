import moved
from bones import placed


def bone(name, parent=-1):
    return dict(name=name, parent=parent, trans=(0.0, 0.0, 0.0), rot=(0.0, 0.0, 0.0), scale=(1.0, 1.0, 1.0))


def test_the_lab_s_ball_table_moves_west_with_its_balls_and_nothing_else_does():
    loaded = dict(bones=[bone('balltables'), bone('balltable8', 0), bone('balltable7_DUP1'), bone('desk_01')], groups=[])
    got = moved.model(loaded, 't001r03/t001r0301_00')
    at = [round(placed(got['bones'], i, (1584.0, 50.0, 0.0))[0]) for i in range(4)]
    assert at == [1550, 1550, 1550, 1584], at
    assert moved.model(loaded, 't001r03/another') is loaded and loaded['bones'][0]['trans'][0] == 0.0
    rows = [dict(id='t001r0301:person:%d' % n, cell=[c, 11], at=[x, 0.63, 11.52]) for n, c, x in ((0, 15, 15.19), (8, 15, 15.85), (1, 16, 16.52), (3, 13, 13.5))]
    out = moved.spots('t001r0301', rows)
    assert [(s['at'][0], s['cell'][0]) for s in out] == [(14.85, 14), (15.51, 15), (16.18, 16), (13.5, 13)]
    assert moved.spots('t001r0302', rows) == rows
