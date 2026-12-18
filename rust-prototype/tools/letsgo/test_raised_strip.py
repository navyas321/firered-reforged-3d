"""raised-strip (BUG-65bc14c9, D-375 / SF-5): a flat strip of Let's Go's town model, a ground material standing 0.2 to 0.5 over the ground round it, over a cell
one walks on (Lavender Town: a green strip with a white edge on the road beside the south houses) was read as ground, drawn, and walked on at its height.
It is a thing standing on a walkable cell: taken away. Made-up parts, no game files."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402


def sheet(key, x0, x1, z0, z1, y, kind='ground', name='flagstones01_area08'):
    a, b, c, d = (x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)
    p = dict(key=key, kind=kind, tris=[(name, (a, b, c)), (name, (a, c, d))], bbox=(x0, x1, z0, z1), low=y, path='town/x')
    p['centre'] = ((x0 + x1) / 2, (z0 + z1) / 2)
    return p


def road(n=8):
    """the road: flagstones over x 0..n, z 0..n at height 0, cut into 1 x 1 sheets so that triangles lie round the strip"""
    out = []
    for i in range(n):
        for j in range(n):
            out.append(sheet((0, i * n + j), i, i + 1, j, j + 1, 0.0, 'paving'))
    return out


def test_a_small_flat_strip_standing_a_third_over_the_road_is_a_raised_strip():
    strip = sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)
    assert area_rules.raised_strips(road() + [strip]) == {(9, 9)}


def test_what_is_not_a_raised_strip_is_left_as_it_is():
    for y in (0.1, 0.8):
        assert area_rules.raised_strips(road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, y)]) == set(), 'a step under 0.2 or over 0.5 is no strip'
    assert area_rules.raised_strips(road() + [sheet((9, 9), 0.5, 7.5, 0.5, 7.5, 0.33)]) == set(), 'a wide plinth is not a strip'
    assert area_rules.raised_strips([sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)]) == set(), 'with no ground round it there is nothing it stands over'
    ramp = sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)
    ramp['tris'] = [(n, tuple((x, y + (0.2 if i == 0 else 0), z) for i, (x, y, z) in enumerate(t))) for n, t in ramp['tris']]
    assert area_rules.raised_strips(road() + [ramp]) == set(), 'a slope is not a flat strip'
    assert area_rules.raised_strips(road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33, kind='prop')]) == set(), 'only a part of ground'


def test_the_strip_is_a_thing_standing_on_the_ground_and_goes():
    parts = road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)]
    area_rules.mark_raised(parts)
    assert parts[-1]['kind'] == 'prop', 'it stands, like the other things of the model'
    fm = dict(id='t', tiles=['........'] * 8, cells=[0] * 64)
    gone, kept, n = area_rules.cull(parts, fm, lambda x, z: 0.0)
    assert (9, 9) in gone, 'over a cell one walks on: taken away (SF-5)'
    # over a cell FireRed blocks it stays as it was (ground): the order was strips over cells one walks on only; the measure of the 1.1.0 files found
    # 76 (Cinnabar) and 75 (Route 23) such strips that the prop kind would have let S-30 (prop_off_ground) take away. Changed from "goes too" (the
    # first design, which took them): the coordinator's order is walkable cells only.
    parts2 = road() + [sheet((9, 9), 3.2, 3.8, 2.2, 3.0, 0.33)]
    area_rules.mark_raised(parts2)
    fm2 = dict(id='t', tiles=['........'] * 3 + ['....X...'] + ['........'] * 4, cells=[0] * 64)
    gone2, _, _ = area_rules.cull(parts2, fm2, lambda x, z: 0.0)
    assert (9, 9) not in gone2 and parts2[-1]['kind'] == 'ground' and not parts2[-1].get('raised')


def test_a_narrow_tread_or_sliver_is_a_step_or_an_edge_not_a_strip():
    # measured on the 1.1.0 files: Indigo Plateau's stair treads are 2.44 x 0.2, Cerulean's, Route 5's and Route 10's slivers are 0.25 to 0.44 wide
    assert area_rules.raised_strips(road() + [sheet((9, 9), 2.0, 4.44, 3.0, 3.2, 0.33)]) == set(), 'a tread 2.44 x 0.2 stays'
    assert area_rules.raised_strips(road() + [sheet((9, 9), 3.0, 3.3, 2.0, 4.0, 0.33)]) == set(), 'a sliver 0.3 wide stays'
    assert area_rules.raised_strips(road() + [sheet((9, 9), 3.0, 3.6, 2.0, 4.0, 0.33)]) == {(9, 9)}, 'a strip 0.6 x 2.0 (Lavender-like) goes'


def test_the_models_own_lawn_cards_are_not_a_raised_strip():
    # measured on the 1.1.0 files: Vermilion's, Route 11's and Viridian's hits are grass01_com* lawn cards (as Cerulean's), not Lavender's block02 strip
    for name in ('grass01_com_plane02', 'grass01_com_001', 'grass01_com_soil01_com'):
        assert area_rules.raised_strips(road() + [sheet((9, 9), 3.0, 3.8, 2.0, 3.2, 0.4, name=name)]) == set(), name
    assert area_rules.raised_strips(road() + [sheet((9, 9), 3.0, 3.8, 2.0, 3.2, 0.33, name='block02_area08')]) == {(9, 9)}


def test_the_setup_row_names_lavender_the_one_map_with_a_strip_over_a_walkable_cell():
    # measured on the 1.1.0 install's made files (every non-cave map): four strips of block02_area08 in Lavender, none elsewhere over a walkable cell
    import json
    row = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery',
                                      'flat-strips-lying-on-a-walkable-road-are-taken-away.json'), encoding='utf-8'))
    assert row['areas'] == ['lavender'] and row['at'] == '1.2.0'
