"""One body of rock: a lip is laid out past a north crest only where the mass ends (ground or water below), never over its own rock."""
import made_ground
from test_made_ground import fringed, model_points, rock_zone


def stacked_tops():
    """A top at 1.0 north of a face and a top at 1.5: the step between them looks north, over the mass's own rock."""
    zone = rock_zone(['...', '###', '###', '###', '...'], [[0] * 3, [0] * 3, [0] * 3, [50] * 3, [0] * 3])
    zone['tops'] = ['   ', 'TTT', '   ', 'TTT', '   ']
    return made_ground.faces(zone, {'r': 1.0}, lambda role: 'rock')


def laid_out(sides):
    """The mesh points that stand north of the leaning face itself: a lip laid out past its crest."""
    foot, crest = sides[0][0][0], sides[0][0][-1]
    face = lambda y: foot[2] + (crest[2] - foot[2]) * (y - foot[1]) / (crest[1] - foot[1])
    got = model_points({'course_rock': sides}, dict(whole=fringed(1.0), half=fringed(0.5)))
    return [(p[0] / 100, p[1] / 100, p[2] / 100) for p in got if p[2] / 100 < face(p[1] / 100) - 0.02]


def inner(sides):
    """The north steps on the line z = 2 that are lower than a course."""
    return [s for s in sides if s[0][0][2] == s[1][0][2] == 2.0 and s[0][-1][1] - s[0][0][1] < 0.6]


def test_no_lip_is_laid_out_over_the_mass_s_own_rock():
    sides = inner(stacked_tops()['course_rock'])
    assert sides
    assert not laid_out(sides)


def test_the_same_mass_over_lawn_keeps_its_laid_lip():
    zone = rock_zone(['...', '###', '###', '...'], [[0] * 3, [50] * 3, [50] * 3, [0] * 3])
    zone['tops'] = ['   ', 'TTT', '   ', '   ']
    faces = made_ground.faces(zone, {'r': 1.0}, lambda role: 'rock')
    north = [s for s in faces['course_rock'] if s[0][0][2] == s[1][0][2] == 1.0]
    assert north
    assert laid_out(north)
