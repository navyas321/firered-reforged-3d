"""Route 12's boardwalk (maps-read, 12-22): the model's own cliff faces that run into the bank ended a quarter of a tile past it over the water (a flap) or short
of it (a slit into the underside). A made file, the step run to its end."""
import shore
import world_fit

from test_shore_slope import wall

# the water is east of the line x = 12.5, the land west of it
EDGE = dict(a=(12.5, 4.5), b=(12.5, 5.5), d=(-1, 0), tops=(2.1, 2.1), bottom=-0.8, source='made')


def cross(x0, x1, z, lo=-1.0, hi=0.45):
    """A cliff face standing across the line, from x0 to x1."""
    return [[(x0, lo, z), (x1, lo, z), (x1, hi, z)], [(x0, lo, z), (x1, hi, z), (x0, hi, z)]]


def ends(path):
    return sorted({(round(min(v[0] for v in t), 2), round(max(v[0] for v in t), 2), round(t[0][2], 2)) for _, t in world_fit.glb_triangles(path)})


def test_a_face_that_ends_past_the_bank_or_short_of_it_ends_at_it(tmp_path):
    path = wall(tmp_path, cross(11.25, 12.25, 4.6) + cross(11.25, 12.75, 5.4))
    assert shore.square_ends(path, [EDGE]) == 4, "two heights of each of the two ends"
    assert ends(path) == [(11.25, 12.5, 4.6), (11.25, 12.5, 5.4)]


def test_a_face_away_from_the_banks_ends_or_not_going_on_into_the_land_is_left(tmp_path):
    kept = cross(11.25, 12.25, 5.0) + cross(12.25, 12.75, 4.6) + cross(11.25, 12.25, 4.6, hi=3.0)
    path = wall(tmp_path, kept)
    before = ends(path)
    assert shore.square_ends(path, [EDGE]) == 0 and ends(path) == before


def test_an_update_makes_the_maps_the_rule_reaches_again():
    """The mend changes made files, so it has a row. Its 47 maps: the rule run over a copy of each made map's scenes."""
    import json
    import os
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'installer', 'recipes', 'letsgo_scenery', 'a-cliff-face-ends-on-the-banks-line.json')
    with open(path, encoding='utf-8') as f:
        row = json.load(f)
    assert len(row['areas']) == 47 and {'route12', 'route20', 'route23'} <= set(row['areas']) and row['at'] == '1.4.1'
