"""Where two walls with different feet meet under one crest they share one line: no thin face stands between them (BUG-5e1a7bc1, Cape Brink)."""
import math

import made_ground
import pytest
from test_made_ground import block_field, course_lines, holes

R, G, B, S = 'rock', 'grass', 'bed', 'sand'
NARROW = getattr(made_ground, 'NARROW', 0.35)
JOINTS = {      # NW, NE, SW, SE as (height, role)
    'the_water_s_inside_corner': [(4.31, R), (4.31, R), (1.1, B), (1.81, S)],      # Cape Brink (17, 29): one run, its foot steps from sand to water
    'the_rock_s_outside_corner_at_water': [(1.1, B), (4.31, R), (1.1, B), (1.81, S)],      # Cape Brink (16, 27): water west, sand south
    'a_run_over_two_lawns': [(3.0, R), (3.0, R), (1.0, G), (1.5, G)],
    'the_rock_s_outside_corner_over_two_lawns': [(1.0, G), (3.0, R), (1.0, G), (1.5, G)],
}
KEPT = {
    'the_rock_s_inside_corner': [(3.0, R), (3.0, R), (3.0, R), (1.0, G)],      # one foot: nothing to join
    'a_lower_tier_that_leans': [(2.0, R), (3.0, R), (1.0, G), (1.0, G)],      # its own crest is drawn back: the wide hip face stays
}
CLIFF = lambda role: 'cliff'


def made(monkeypatch, four):
    return made_ground.faces(block_field(monkeypatch, four), {'r': 1.0}, CLIFF)


def width(a, b, c):
    """How wide a triangle stands: its least height."""
    u, v = [b[n] - a[n] for n in range(3)], [c[n] - a[n] for n in range(3)]
    area = math.sqrt(sum((u[i] * v[j] - u[j] * v[i]) ** 2 for i, j in ((1, 2), (2, 0), (0, 1))))
    return area / max(math.dist(a, b), math.dist(b, c), math.dist(c, a))


def wedges(faces, crest):
    """(width, lines) of the cap pieces that come to a point at their foot and reach the crest: a face between two walls."""
    return [(round(width(left[0], left[-1], right[-1]), 3), left, right) for role, sides in faces.items() if role.startswith('course_')
            for left, right in sides if left[0] == right[0] and max(left[-1][1], right[-1][1]) > crest - 1e-6]


def at_the_joint(faces, crest):
    """The upright lines that end at the crest and start within a third of a cell of the joint (2, 2), the lowest foot first."""
    return sorted({tuple(line) for line in course_lines(faces)
                   if abs(line[-1][1] - crest) < 1e-6 and max(abs(line[0][0] - 2), abs(line[0][2] - 2)) < 0.34}, key=lambda line: line[0][1])


@pytest.mark.parametrize('name', sorted(JOINTS))
def test_no_face_narrower_than_the_set_width_stands_between_two_walls(monkeypatch, name):
    crest = max(h for h, _ in JOINTS[name])
    thin = [w for w in wedges(made(monkeypatch, JOINTS[name]), crest) if w[0] < NARROW]
    assert not thin, thin


@pytest.mark.parametrize('name', sorted(JOINTS))
def test_the_wall_with_the_higher_foot_starts_on_the_line_of_the_wall_with_the_lower(monkeypatch, name):
    """No part of a face stands free of both walls: from the higher foot up, the two walls have one line."""
    crest = max(h for h, _ in JOINTS[name])
    lines = at_the_joint(made(monkeypatch, JOINTS[name]), crest)
    assert len({line[0] for line in lines}) >= 2, lines
    low = lines[0]
    for line in lines[1:]:
        if line[0] != low[0]:
            assert line[0] in low and line[1:] == low[low.index(line[0]) + 1:], (low, line)


@pytest.mark.parametrize('name', sorted(JOINTS))
def test_a_joint_of_two_feet_has_no_gap(monkeypatch, name):
    for row in (None, CLIFF):
        assert not holes(block_field(monkeypatch, JOINTS[name]), (0.76, 0.76, 3.24, 3.24), row)


@pytest.mark.parametrize('name', sorted(JOINTS))
def test_the_ground_s_corner_goes_no_further_than_the_set_width(monkeypatch, name):
    faces = made(monkeypatch, JOINTS[name])
    for role in (G, S):
        for quad in faces.get(role, ()):
            for p in quad:
                assert max(abs(p[0] - round(2 * p[0]) / 2), abs(p[2] - round(2 * p[2]) / 2)) < NARROW, (role, quad)


@pytest.mark.parametrize('name', sorted(KEPT))
def test_a_corner_with_one_foot_or_a_leaning_tier_is_as_it_was(monkeypatch, name):
    faces = made(monkeypatch, KEPT[name])
    assert all(float(2 * p[0]).is_integer() and float(2 * p[2]).is_integer() for quad in faces[G] for p in quad), faces[G]
    if name == 'a_lower_tier_that_leans':
        feet = {line[0] for line in course_lines(faces) if line[-1] == (2.5, 3.0, 1.5)}
        # two cells tall: the hip face stays, and the middle ground stands on the one corner line too, also where its bank leans (rule C)
        assert feet == {(2.0, 1.0, 2.0), (2.0, 2.0, 1.5), (2.25, 2.0, 1.75), (2.5, 1.0, 2.0)}, feet


def test_a_low_shore_under_a_lawn_is_no_wall_to_join():
    """A lawn a step over a lower walk, both on the water: the lawn's side is a bank and a strip, no one face to the bed."""
    zone = dict(kind='route', cells=['~.', '~.'], walls=['  ', '  '], floor=['gg', 'gg'], floor_kinds={'g': 'grass'}, heights=[[0, 31], [0, 0]])
    faces = made_ground.faces(zone, {'r': 1.0}, CLIFF)
    low = [p for quad in faces[G] for p in quad if abs(p[1]) < 1e-6 and p[0] >= 1.0]
    assert low and all(float(2 * p[0]).is_integer() and float(2 * p[2]).is_integer() for p in low), low
