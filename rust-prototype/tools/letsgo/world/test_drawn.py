"""Every setting the maker's test names has its word in drawn.py, and no other: none is dropped without saying so."""
import drawn
import test_make_materials as named


def test_every_setting_says_whether_it_is_drawn():
    for kind, names in (('maps', named.MAPS), ('switches', named.SWITCHES), ('values', named.VALUES), ('colors', named.COLORS)):
        assert sorted(drawn.SETTINGS[kind]) == sorted(names), kind
        assert all(state in (drawn.DRAWN, drawn.PART, drawn.NOT, drawn.NONE) and note for state, note in drawn.SETTINGS[kind].values())
