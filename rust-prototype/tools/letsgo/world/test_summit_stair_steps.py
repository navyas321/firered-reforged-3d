"""BUG-5e1a7bdb: the stair to HO-OH on Navel Rock's summit was a smooth ramp where FireRed draws steps: Let's Go's stone stair was laid on the
made ground of towns and routes alone, and a summit is a cave under the open sky. All places made up."""
from world import make_zone

CUTS = {part: ('pieces/%s.glb' % part, 0.0) for part in ('left', 'middle', 'right', 'narrow_left', 'narrow_right')}


def summit(**more):
    """A floor a step up over another, a flight of two cells between them."""
    return dict(dict(zone='z', kind='cave', sky=True, cells=['#.#'] * 5, floor=['   ', '   ', ' x ', ' x ', '   '], floor_kinds={'x': 'stairs'},
                     heights=[[0, h, 0] for h in (100, 100, 75, 25, 0)]), **more)


def stairs(zone):
    rows = make_zone.dressed(zone, dict(stairs=CUTS, floor={'x': 'pieces/f.glb'}, wall='pieces/w.glb'), ground=False)
    return sorted(r['at'][2] for r in rows if r['model'].startswith('pieces/narrow'))


def test_a_flight_under_the_open_sky_is_laid_with_let_s_go_s_steps():
    assert stairs(summit()) == [2.5, 2.5, 3.5, 3.5]


def test_a_flight_in_a_cave_under_rock_keeps_its_slope():
    assert stairs(summit(sky=False)) == []
