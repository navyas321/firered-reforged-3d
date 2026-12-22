"""route18-wedges, BUG-566bf2ad: on a cell one walks on no sample of the drawn ground is lifted, on any map."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import area_rules  # noqa: E402
import game_data  # noqa: E402
import ground_cut  # noqa: E402

RES = 2
# the five squares that stood up in Route 4's pictures (route4-skirt-east-31-7, s1578-route4-ledge-end-9-10, b6-route4-sand-14-10 and -14-13)
ROUTE4 = [(11, 8), (16, 10), (30, 8), (31, 7), (30, 10)]


def lifted_on(fm):
    """The walked cells with a lifted sample when the model stands 0.2 over the walk everywhere and every third sample is a seam hole."""
    w, h = len(fm['tiles'][0]), len(fm['tiles'])
    holes = [[i % 3 == 0 for i in range(w * RES)] for _ in range(h * RES)]
    over = [[0.2] * (w * RES) for _ in range(h * RES)]
    rows = ground_cut.hole_rim_rows(holes, over, set(), RES, lambda c: area_rules.walkable(fm, c[0], c[1])) or []
    lifted = {(i // RES, j // RES) for j, row in enumerate(rows) for i, ch in enumerate(row) if ch not in '.0'}
    return lifted, {c for c in lifted if area_rules.walkable(fm, *c)}


def test_no_walked_cell_of_any_map_is_lifted():
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    maps = {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}
    assert all(area_rules.walkable(maps['route4'], *c) for c in ROUTE4)
    some = 0
    for mid, fm in sorted(maps.items()):
        lifted, wrong = lifted_on(fm)
        some += bool(lifted)
        assert not wrong, (mid, sorted(wrong)[:8])
    assert some > 100, 'the blocked cells keep their rim'
