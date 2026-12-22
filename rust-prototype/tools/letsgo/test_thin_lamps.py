"""underpass-wall-lamps and roof-lamp-posts-thick: the tunnels' lamps are on the wall and the roof's posts are thin."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_rooms as R  # noqa: E402

PROTO = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')


def test_the_tunnels_lamps_hang_on_the_wall_and_the_roofs_posts_are_thin(tmp_path):
    with open(os.path.join(PROTO, 'rooms.json'), encoding='utf-8') as f:
        data = json.load(f)
    for room in ('UndergroundPath_NorthSouthTunnel', 'UndergroundPath_EastWestTunnel'):
        assert R.made_how(data, room, 'lamp') == 'wall_lamp'
    assert R.made_how(data, 'TrainerTower_Roof', 'lamp post') == 'lamp_post'
    size, ys = R.MAKERS['wall_lamp'](str(tmp_path / 'w.glb'), 1.0, 1.0)
    assert ys[0] > 1.4 and size[2] < 0.35, (size, ys)
    size, ys = R.MAKERS['lamp_post'](str(tmp_path / 'p.glb'), 1.0, 2.0)
    assert max(size[0], size[2]) < 0.4 and ys[0] == 0.0, (size, ys)
