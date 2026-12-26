"""One body of rock where sea lies past the zone's rim: the mass ends as the same cliff in water, its corner one shared line."""
import made_ground
from test_made_ground import rock_zone, triangles, unshared

SEA = -0.4      # a bed's height (BED under the water at 0)


def made(border):
    """Water in the west column, a mass of rock 1.81 high in the east one, both reaching the south rim."""
    zone = dict(rock_zone(['~#', '~#'], [[0, 81], [0, 81]], [' T', ' T']), width=2, height=2, border=border, zone='made')
    return made_ground.faces(zone, {'r': 1.0}, lambda role: 'rock')


def rim_sides(faces):
    """The banded sides that stand along the south rim, under the mass."""
    on_rim = lambda line: line[0][2] > 2.0 and line[-1][2] >= 1.4      # its foot out over the sea, its crest at the rim or back of it
    return [(a, b) for role, sides in faces.items() if role.startswith('course_') for a, b in sides
            if on_rim(a) and on_rim(b)]


def test_a_mass_at_a_rim_with_sea_past_it_ends_as_a_cliff_in_water():
    faces = made('~~~~')
    assert not [q for q in faces.get('wall', []) if all(abs(p[2] - 2) < 0.2 for p in q)], 'no flat wall of another material'
    sides = rim_sides(faces)
    assert sides
    for side in sides:
        for line in side:
            assert line[0][1] <= SEA + 0.01 and line[-1][1] >= 1.8, line
            assert line[-1][2] < line[0][2] - 0.1, 'it leans back north as the west face leans east'


def test_the_corner_of_a_mass_at_the_sea_s_rim_is_one_shared_line():
    faces = made('~~~~')
    west = [line for role, sides in faces.items() if role.startswith('course_') for side in sides for line in side
            if all(p[0] < 1.3 for p in line) and line[0][2] > 1.6]
    south = [line for side in rim_sides(faces) for line in side]
    assert [a for a in west if a in south], (west, south)
    assert not unshared(triangles(faces), (0.6, 1.6, 1.6, 2.1))


def test_with_land_past_the_rim_it_is_as_today():
    faces = made('....')
    assert [q for q in faces.get('wall', []) if all(abs(p[2] - 2) < 0.2 for p in q)]
