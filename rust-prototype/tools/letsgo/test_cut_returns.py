"""BUG-566bf2ad: a cliff face cut on a vertical line gets a side face back to its skirt."""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))

import game_data  # noqa: E402
import riser_skirt  # noqa: E402

# a face looking +z, x 1 to 3, y 0 to 1, at z 0.5; its skirt at z 0 looks the same way and reaches from x 0 to 1.05
FACE = [((1.0, 0.0, 0.5), (3.0, 0.0, 0.5), (3.0, 1.0, 0.5)), ((1.0, 0.0, 0.5), (3.0, 1.0, 0.5), (1.0, 1.0, 0.5))]
SKIRT = [((0.0, 0.0), (1.05, 0.0), 1.0, 1.0, 0.0, (0.0, 1.0), 0.0, 1.05, None)]


def test_the_cut_side_is_closed_back_to_the_skirt_and_no_other():
    (a, b, top, _, bottom, n, *_), = riser_skirt.cut_returns(FACE, SKIRT)
    assert (a, b, top, bottom) == ((1.0, 0.5), (1.0, 0.0), 1.0, 0.0) and n == (-1.0, 0.0), (a, b, n)
    assert riser_skirt.cut_returns(FACE, []) == []
    near = [((0.0, 0.48), (1.05, 0.48), 1.0, 1.0, 0.0, (0.0, 1.0), 0.0, 1.05, None)]
    assert riser_skirt.cut_returns(FACE, near) == [], 'where the two meet there is nothing to close'


def test_every_made_maps_cut_faces_are_closed_and_route_4s_slit():
    """FIRERED_MADE: an import's assets folder. Lists the side faces each map gets; Route 4's is where the sky showed."""
    made = os.environ.get('FIRERED_MADE')
    if not made:
        return
    out = os.path.join(made, 'letsgo')
    with open(os.path.join(out, 'scenery.json'), encoding='utf-8') as f:
        manifest = json.load(f)
    with open(game_data.data_file('world.json', PROTO), encoding='utf-8') as f:
        world = json.load(f)['maps']
    maps = {m['id']: m for m in (world.values() if isinstance(world, dict) else world)}
    closed = {}
    for mid, entry in manifest.items():
        read = riser_skirt.read_map(out, mid, entry, maps[mid]) if mid in maps else None
        if read is None or read[0].seams_only:
            continue
        closed[mid] = riser_skirt.cut_returns(read[0].cliffs, riser_skirt.plan(read[0]))
        print(mid, len(closed[mid]))
    assert any(abs(a[0] - 22.25) < 0.1 and 1.0 < a[1] < 2.0 and 11.3 < bot < 12.2 for a, _, _, _, bot, *_ in closed['route4']), closed['route4']
