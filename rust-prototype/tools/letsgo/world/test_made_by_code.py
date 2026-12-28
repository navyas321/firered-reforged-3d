"""A kept place says what made it: its record holds the maker's own code too, on the developer's runs (a mend of make_zone.py changed no zone
file and no dress, and 163 of 416 places of a whole run kept their old models)."""
import make_zone

ZONE, ASKED = dict(zone='z', kind='town', source={'x': 1}), []


def tree(root, helper='A = 1\n'):
    for name, text in (('world/make.py', 'import helper\n'), ('layers/lay.py', 'from added import make\n'), ('layers/added/make.py', 'X = 1\n'),
                       ('helper.py', helper), ('unused.py', 'B = 1\n'), ('world/test_make.py', 'import unused\n')):
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_bytes(text.encode())
    return str(root)


def test_the_maker_s_code_is_what_world_and_layers_import(tmp_path):
    first = make_zone.maker_code(tree(tmp_path / 'a'))
    assert make_zone.maker_code(tree(tmp_path / 'b', 'A = 1\r\n')) == first, 'a line end is no change'
    assert make_zone.maker_code(tree(tmp_path / 'c', 'A = 2\n')) != first, 'an imported file counts'
    again = tmp_path / 'd'
    tree(again)
    (again / 'unused.py').write_bytes(b'B = 2\n')
    (again / 'world' / 'test_make.py').write_bytes(b'import unused, helper\n')
    assert make_zone.maker_code(str(again)) == first, 'what the maker does not import, and its tests, do not count'


def test_a_record_holds_the_code_only_where_it_is_asked(monkeypatch):
    monkeypatch.delenv('FR3D_LETSGO_MADE_BY_CODE', raising=False)
    plain = make_zone.record_of(ZONE, ASKED)
    monkeypatch.setattr(make_zone, 'maker_code', lambda root=None: 'one')
    assert make_zone.record_of(ZONE, ASKED) == plain, "a player's update keeps what it did not name"
    monkeypatch.setenv('FR3D_LETSGO_MADE_BY_CODE', '1')
    one = make_zone.record_of(ZONE, ASKED)
    monkeypatch.setattr(make_zone, 'maker_code', lambda root=None: 'two')
    assert one != plain and make_zone.record_of(ZONE, ASKED) != one
