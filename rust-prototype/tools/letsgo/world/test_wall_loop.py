"""BUG-5e1a7cb6: a wall picture whose sheet does not meet itself is read inside a window and begun again there."""
import json

from world import made_rooms, make_zone

WINDOW = [0.0875, 0.8925]


def quad(u, repeat=0.165, kind='wall'):
    return ((3, 4), kind, [((3.0, 0.0, 5.0), (u, 0.2)), ((4.0, 0.0, 5.0), (u + repeat, 0.2)),
                           ((4.0, 2.0, 5.0), (u + repeat, 0.7)), ((3.0, 2.0, 5.0), (u, 0.7))], (0, 0, 1))


def across(quads):
    return [(round(c[0][0][0], 4), round(c[1][0][0], 4), round(c[0][1][0], 4), round(c[1][1][0], 4)) for _, _, c, _ in quads]


def test_a_face_over_the_window_s_end_is_split_and_begins_again():
    got = made_rooms.looped([quad(0.85)], WINDOW)
    seam = 3 + (0.8925 - 0.85) / 0.165
    assert across(got) == [(3.0, round(seam, 4), 0.85, 0.8925), (round(seam, 4), 4.0, 0.0875, 0.21)]
    assert all(c[3][1][0] == c[0][1][0] and c[2][1] == (c[1][1][0], 0.7) for _, _, c, _ in got)


def test_a_face_outside_the_window_is_read_inside_it():
    # (0.9 is past the window: 0.9 - 0.805 = 0.095; a side wall counts down from zero)
    assert across(made_rooms.looped([quad(0.9)], WINDOW)) == [(3.0, 4.0, 0.095, 0.26)]
    assert across(made_rooms.looped([quad(-0.5)], WINDOW)) == [(3.0, 4.0, 0.305, 0.47)]


def test_no_window_and_other_materials_are_left():
    assert made_rooms.looped([quad(0.85)], None) == [quad(0.85)]
    assert made_rooms.looped([quad(0.85, kind='cap')], WINDOW) == [quad(0.85, kind='cap')]


def test_an_added_center_s_wall_is_read_inside_the_window():
    with open(make_zone.DRESS, encoding='utf-8') as f:
        assert json.load(f)['kinds']['room_center']['wall_loop'] == WINDOW
