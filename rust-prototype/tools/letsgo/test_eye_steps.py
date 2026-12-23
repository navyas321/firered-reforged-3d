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


def read(monkeypatch, clip, tracks):
    root = Node({2: Node({0: [Node({0: 'eye', 2: tracks})]})})
    monkeypatch.setattr(eye_steps.anim_names, 'file_indexes', lambda files, hashes: {clip: 0})
    monkeypatch.setattr(eye_steps, 'T', lambda d, at: root)
    return eye_steps.closed_steps([(0, b'\x00' * 8)], {})


SHEET = ((0, 0.0), (20, 0.25), (40, 0.5), (60, 0.75))


def test_a_person_s_shut_eyes_are_the_third_cell_down_the_first_layer(monkeypatch):
    assert read(monkeypatch, 'zz9999_eye01', [fixed('L0UVTranslateU', 0.0), keyed('L0UVTranslateV', *SHEET)]) == {'eye': (0.0, 0.5)}
    assert read(monkeypatch, 'zz9999_eye01', [keyed('L0UVTranslateV', *SHEET)]) == {'eye': (0.0, 0.5)}
    assert read(monkeypatch, 'zz9999_eye01', [keyed('ColorUVTranslateV', *SHEET)]) == {}


def test_a_pokemon_s_clip_is_read_as_before(monkeypatch):
    u, v = keyed('ColorUVTranslateU', (0, 0.0), (20, 0.5)), keyed('ColorUVTranslateV', (0, 0.0), (20, -0.25))
    assert read(monkeypatch, 'eye01', [u, v]) == {'eye': (0.5, -0.25)}
    assert read(monkeypatch, 'eye01', [v]) == {}


def test_a_person_whose_pack_holds_no_eye_clip_shuts_his_eyes_as_the_others_do(monkeypatch):
    monkeypatch.setattr(eye_steps.anim_names, 'file_indexes', lambda files, hashes: {})
    assert eye_steps.closed_steps([], {}, people=True) == {'eye': (0.0, 0.5)}
    assert eye_steps.closed_steps([], {}) == {}, 'a Pokemon with no clip has no eyelid to show'
    # A clip that moves nothing is the game's own: he does not blink there either.
    assert read(monkeypatch, 'zz9999_eye01', [fixed('L0UVTranslateU', 0.0), fixed('L0UVTranslateV', 0.0)]) == {}
