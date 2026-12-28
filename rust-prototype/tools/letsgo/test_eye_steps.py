"""The closed step read from a made-up eye clip: a Pokemon's (`eye01`, the colour layer) and a person's (`zz9999_eye01`, the first layer)."""
import eye_steps


class Node:
    """What gfbmdl.T gives of a table, over a dict: field number to value."""

    def __init__(self, fields):
        self.fields = fields

    def scalar(self, i, fmt):
        return self.fields.get(i)

    def scalars(self, i, fmt):
        return self.fields.get(i)

    def table(self, i):
        return self.fields.get(i)

    def tables(self, i):
        return self.fields.get(i, [])

    def string(self, i):
        return self.fields.get(i)


def keyed(name, *steps):
    return Node({0: name, 1: 3, 2: Node({0: [f for f, _ in steps], 1: [v for _, v in steps]})})


def fixed(name, value):
    return Node({0: name, 1: 1, 2: Node({0: value})})


def read(monkeypatch, clip, tracks, **more):
    root = Node({2: Node({0: [Node({0: 'eye', 2: tracks})]})})
    monkeypatch.setattr(eye_steps.anim_names, 'file_indexes', lambda files, hashes: {clip: 0})
    monkeypatch.setattr(eye_steps, 'T', lambda d, at: root)
    return eye_steps.closed_steps([(0, b'\x00' * 8)], {}, **more)


SHEET = ((0, 0.0), (20, 0.25), (40, 0.5), (60, 0.75))


def test_a_person_s_shut_eyes_are_the_third_cell_down_the_first_layer(monkeypatch):
    assert read(monkeypatch, 'zz9999_eye01', [fixed('L0UVTranslateU', 0.0), keyed('L0UVTranslateV', *SHEET)]) == {'eye': (0.0, 0.5)}
    assert read(monkeypatch, 'zz9999_eye01', [keyed('L0UVTranslateV', *SHEET)]) == {'eye': (0.0, 0.5)}
    assert read(monkeypatch, 'zz9999_eye01', [keyed('ColorUVTranslateV', *SHEET)]) == {}


def test_a_pokemon_s_clip_is_read_as_before(monkeypatch):
    u, v = keyed('ColorUVTranslateU', (0, 0.0), (20, 0.5)), keyed('ColorUVTranslateV', (0, 0.0), (20, -0.25))
    assert read(monkeypatch, 'eye01', [u, v]) == {'eye': (0.5, -0.25)}
    assert read(monkeypatch, 'eye01', [v]) == {}


def test_a_pokemon_whose_clip_holds_one_axis_still_blinks(monkeypatch):
    # WEEZING and EXEGGCUTE: the clip steps V and holds U fixed.
    u, v = fixed('ColorUVTranslateU', 1.0), keyed('ColorUVTranslateV', (0, 0.0), (20, 0.5))
    assert read(monkeypatch, 'eye01', [u, v]) == {'eye': (0.0, 0.5)}
    assert read(monkeypatch, 'eye01', [u, v], absolute=True) == {'eye': (1.0, 0.5)}


def test_a_person_whose_pack_holds_no_eye_clip_shuts_his_eyes_as_the_others_do(monkeypatch):
    monkeypatch.setattr(eye_steps.anim_names, 'file_indexes', lambda files, hashes: {})
    assert eye_steps.closed_steps([], {}, people=True) == {'eye': (0.0, 0.5)}
    assert eye_steps.closed_steps([], {}) == {}, 'a Pokemon with no clip has no eyelid to show'
    # A clip that moves nothing is the game's own: he does not blink there either.
    assert read(monkeypatch, 'zz9999_eye01', [fixed('L0UVTranslateU', 0.0), fixed('L0UVTranslateV', 0.0)]) == {}


def test_the_shut_cell_of_an_eye_on_a_sheet_of_two_columns_is_the_games_own():
    # Ivysaur blinked from one open picture to another. His sheet is two columns by four rows and his material lays the eye twice
    # across (scale 2), at translate 1. The clip's translate is added to the raw place BEFORE that scale: its frames 0, 10, 20, 30 are
    # then one column's open, half shut, shut and lowered; added after it they are open, another eye's arc, open and an empty cell.
    # So the shut place is (raw + closed) x scale, and from a model written at (raw + rest) x scale the step is the difference x scale.
    assert eye_steps.face_shift((1.0, 0.5), (1.0, 0.0), (2.0, 1.0)) == (0.0, -0.5)
    assert eye_steps.face_shift((0.5, 0.0), (1.0, 0.0), (2.0, 1.0)) == (1.0, 0.0)
    # (the translate is taken off the coordinate, so the step goes the other way: test_face_rule.py)
    # an axis the sheet is laid once along steps by the difference itself: an eye that already rests on the closed cell takes no step
    assert eye_steps.face_shift((0.0, 0.5), (0.0, 0.5), (1.0, 1.0)) == (0.0, 0.0)


def test_the_clips_own_shut_place_is_read_beside_the_step(monkeypatch):
    u, v = keyed('ColorUVTranslateU', (0, 1.0), (20, 1.0)), keyed('ColorUVTranslateV', (0, 0.0), (20, 0.5))
    assert read(monkeypatch, 'eye01', [u, v], absolute=True) == {'eye': (1.0, 0.5)}
