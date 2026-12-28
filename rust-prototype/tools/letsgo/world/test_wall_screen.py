"""BUG-5e1a7bd8, Silph 7F: a computer hung on a wall was a bare dark grey square. A screen one knows as a screen: a dark rim round a lit face."""
from world import made_gates


def test_a_wall_screen_is_a_lit_face_in_a_dark_rim():
    parts = dict(made_gates.parts('wall_screen', 1))
    rim, lit = parts['screen_rim'], parts['screen_light']
    assert rim[0] < lit[0] and lit[1] < rim[1] and rim[2] < lit[2] and lit[3] < rim[3] and lit[5] > rim[5]
    assert sum(made_gates.OWN['screen_light'][:3]) > 3 * sum(made_gates.OWN['screen_rim'][:3])
