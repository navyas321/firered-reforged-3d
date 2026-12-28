"""From a cave gate's arch in there is only dark: a wall the unseen pass stood on the cell beside the mouth poked a lit point of rock
into the opening at both sides (BUG-5e1a7bc5, seen 12-28)."""
import unseen

ZONE = dict(cells=['#####', '#####', '#####', '.....'], mouths=[[2, 3]], doors=[{'cells': [[2, 3]]}])


def test_no_wall_is_stood_beside_or_behind_a_gates_mouth(tmp_path, monkeypatch):
    (tmp_path / 'layers').mkdir()
    (tmp_path / 'layers' / 'z.json').write_text('{}', encoding='utf-8')
    monkeypatch.setattr(unseen, 'alike', lambda some, *a, **k: some)
    got = unseen.cells(str(tmp_path), 'z', ZONE, [], [], own=False)
    assert not {(1, 2), (2, 2), (3, 2), (1, 1), (2, 1), (3, 1)} & set(got)
    assert {(0, 2), (4, 2)} <= set(got)
