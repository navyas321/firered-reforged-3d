"""BUG-5e1a7bdb: on Mt. Ember's summit RED stood behind a flat brown block just south of the floor, where FireRed's stair runs on: the summit
is a cave under the open sky, and its stair past the way out was not taken as lying. All places made up."""
from world import made_ground, make_zone


def summit(**more):
    """A floor on a top: a door south at (2,0), the flight's cells below it shut and floored as stairs, three wide."""
    return dict(dict(kind='cave', sky=True, cells=['##.##', '#####', '#####', '#####'], floor=['     ', ' xxx ', ' xxx ', '     '],
                     floor_kinds={'x': 'stairs'}, doors=[dict(id='z:door:0', cells=[[2, 0]], dir='south')]), **more)


def test_a_stair_past_a_way_out_lies_under_the_open_sky_across_its_whole_width():
    assert make_zone.lying_stairs(summit()) == {(x, z): 180 for x in (1, 2, 3) for z in (1, 2)}


def test_a_cave_under_rock_has_no_lying_stair():
    assert make_zone.lying_stairs(summit(sky=False)) == {}


def test_the_stair_past_a_summit_s_floor_goes_down_as_steps():
    """The judge: the stair's cells go DOWN from the floor. They kept the floor's own height while the flank fell beside them, a brown block."""
    zone = summit(heights=[[0] * 5 for _ in range(4)])
    half = made_ground.surface(zone, {'r': 1.0})
    for x in (1, 2, 3):
        downs = [half[2 * x, j][0] for j in range(2, 6)]      # rows 1 and 2, north half and south half
        assert downs[0] <= 0 and downs == sorted(downs, reverse=True) and len(set(downs)) == 4, downs
        assert downs[-1] < -0.5
    assert half[4, 0][0] == 0, "the floor's own cell stays where it was"
    assert {c: r for c, (_, r) in made_ground.flights(zone).items() if c[1] > 0} == {(x, z): 0.5 for x in (1, 2, 3) for z in (1, 2)}, 'its pieces climb north'
