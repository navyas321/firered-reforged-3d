"""fence-fill-whole (Route 2's fence rows were one thin grey rod lying in the grass, no posts): a fence cell's donor is a WHOLE fence, a rail and the posts that
touch it, as one piece at the model's own heights over its own ground. A rail with no post is never a donor while a whole one exists (its underside stands clear
of its ground in the model; set down on the ground it is a rod). Made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
from test_area_rules import made_map  # noqa: E402


def piece(key, x0, x1, z0, z1, y0, y1):
    a, b, c, d = (x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1)
    return dict(kind='fence', key=key, centre=((x0 + x1) / 2, (z0 + z1) / 2), bbox=(x0, x1, z0, z1), low=y0, path='', tris=[('roadfence01_com', (a, b, c)), ('roadfence01_com', (a, c, d))])


def rail(key, x0=0.0, y=6.9):      # a rail 1.2 long whose underside stands 0.4 over the ground the posts stand on (6.5)
    return piece(key, x0, x0 + 1.2, 0.0, 0.1, y, y + 0.07)


def post(key, x, y0=6.5):          # a post 0.12 wide, from the ground to 7.11
    return piece(key, x, x + 0.12, 0.0, 0.1, y0, 7.11)


def thing(p):
    return dict(kind='fence', parts=[p], centre=p['centre'], bbox=p['bbox'])


def pool(*ps):
    return area_rules.sources(models(*ps), 'fence')


def models(*ps):
    return [('m', [thing(p) for p in ps])]


def test_touching_rail_and_posts_become_one_donor():
    r, p1, p2, far = rail((0, 1)), post((0, 2), 0.0), post((0, 3), 1.1), post((0, 4), 5.0)
    got = area_rules.whole_fences(pool(r, p1, p2, far))
    assert len(got) == 1, 'one rail: one whole fence'
    assert {q['key'] for q in got[0][1]['parts']} == {(0, 1), (0, 2), (0, 3)}, 'the rail and the two posts that touch it; not the post 5 away'
    assert got[0][1]['bbox'][0] == 0.0 and abs(got[0][1]['bbox'][1] - 1.22) < 1e-9 and got[0][1]['kind'] == 'fence'


def test_a_rail_with_no_post_is_refused_as_a_donor_while_a_whole_fence_exists():
    lone, whole_rail, p1 = rail((0, 1), 10.0), rail((0, 2)), post((0, 3), 0.0)
    got = area_rules._pool('fence', models(lone, whole_rail, p1), [], 0.0, False, True)
    keys = [{q['key'] for q in t['parts']} for _, t in got]
    assert keys == [{(0, 2), (0, 3)}], 'only the rail with its post'
    assert area_rules.whole_fences(pool(lone)) == [], 'a rail alone makes no whole fence'


def test_the_seated_piece_keeps_the_rail_its_height_over_the_ground():
    got = area_rules.whole_fences(pool(rail((0, 1)), post((0, 2), 0.0), post((0, 3), 1.1)))[0][1]
    low = min(v[1] for q in got['parts'] for _, tri in q['tris'] for v in tri)
    rail_low = min(v[1] for _, tri in got['parts'][0]['tris'] for v in tri)
    assert low == 6.5 and abs(rail_low - low - 0.4) < 1e-9, 'a piece is seated by its lowest vertex (the posts\' foot), so the rail stays 0.4 over the ground'


def fence_cell():
    fm = made_map(['X'], fence_metatiles=[5])
    fm['cells'] = [5]
    return fm


def test_a_fence_cell_takes_the_whole_fence_not_the_lone_rail_nearer_to_it():
    lone = rail((0, 1), -0.2)      # nearer to the cell than the whole one
    whole = [rail((0, 2), 3.0), post((0, 3), 3.0), post((0, 4), 4.1)]
    out = area_rules.fill(fence_cell(), [[0.0]], models(lone, *whole), [])
    assert [list(k) for k in sorted(tuple(k) for k in out[0]['source']['parts'])] == [[0, 2], [0, 3], [0, 4]], out[0]


def test_a_map_with_no_whole_fence_takes_the_next_tier_and_a_cell_is_never_left_open():
    lone = rail((0, 1))
    kit = [('kit', [thing(rail((1, 2), 3.0)), thing(post((1, 3), 3.0)), thing(post((1, 4), 4.1))])]
    out = area_rules.fill(fence_cell(), [[0.0]], models(lone), [], more=lambda: (kit, []))
    assert out[0]['source']['model'] == 'kit', 'the kit\'s whole fence, not this map\'s lone rail'
    out = area_rules.fill(fence_cell(), [[0.0]], models(lone), [], more=lambda: ([], []))
    assert out[0]['source'] is not None and out[0]['source']['model'] == 'm', 'no whole fence anywhere: the rail alone, never an open cell'


def test_a_panel_that_is_one_part_is_a_whole_fence_by_itself():
    # Cerulean's picket panels: one part 2.8 long and 0.4 tall, standing on the ground; no separate post. A rail is 0.12 tall at most (the real parts).
    panel = piece((0, 9), 0.0, 2.8, 0.0, 0.1, 6.5, 6.9)
    got = area_rules.whole_fences(pool(panel, rail((0, 1), 10.0)))
    assert [{q['key'] for q in t['parts']} for _, t in got] == [{(0, 9)}], 'the panel is a donor alone; the rail with no post is none'
    out = area_rules.fill(fence_cell(), [[0.0]], models(rail((0, 1), -0.2), panel), [])
    assert [tuple(k) for k in out[0]['source']['parts']] == [(0, 9)], 'the cell takes the panel, not the nearer lone rail'


def test_the_upper_and_the_lower_rail_over_the_same_posts_are_one_piece():
    upper, lower = rail((0, 1), 0.0, 6.9), rail((0, 2), 0.0, 6.7)      # Route 2: two rails, 0.2 apart in height, one line in plan
    p1, p2 = post((0, 3), 0.0), post((0, 4), 1.1)
    got = area_rules.whole_fences(pool(upper, lower, p1, p2))
    assert len(got) == 1 and {q['key'] for q in got[0][1]['parts']} == {(0, 1), (0, 2), (0, 3), (0, 4)}, 'both rails and both posts: ONE donor'
    nxt = rail((0, 5), 1.1, 6.9)      # the next run starts at the shared post: another piece, not the same span
    got = area_rules.whole_fences(pool(upper, nxt, p1, p2))
    assert len(got) == 2, 'two runs that only meet at a post are two pieces'


def test_a_roofs_railing_is_no_donor():
    roof = piece((9, 0), 0.0, 1.2, 0.0, 0.1, 15.6, 16.1)     # nine tiles over the model's ground fences
    ground = rail((0, 1)), post((0, 2), 0.0), post((0, 3), 1.1)
    got = area_rules._pool('fence', models(roof, *ground), [], 0.0)
    assert [t['parts'][0]['key'] for _, t in got] == [(0, 1)]
