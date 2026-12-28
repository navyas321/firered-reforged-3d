"""A step that makes fewer than it was asked for says which by name (12-28: the moves step ended as if whole with 184 files of 245)."""
import json

import pytest

import import_letsgo_effects as effects
import import_letsgo_items as items
import import_letsgo_kit as kit


def test_a_kit_piece_let_s_go_s_file_lacks_is_named(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(kit.gfbmdl, 'load', lambda data: dict(bones=[dict(name='flower01' if data[4] == 1 else 'other')]))
    monkeypatch.setattr(kit, 'whole_model', lambda data, pictures, dst: {})
    monkeypatch.setattr(kit, 'bed_textures', lambda texdir, out: texdir)
    files = [('a', bytes([0x20, 0, 0, 0, 1])), ('b', bytes([0x20, 0, 0, 0, 2]))]
    made = kit.build_pieces(files, {'flower01': 'flower', 'kairiki_rock': 'boulder'}, str(tmp_path), str(tmp_path), str(tmp_path))
    assert list(made) == ['flower']
    assert 'kit: 1 of 2 not made: boulder' in capsys.readouterr().out


def test_an_item_with_no_picture_is_named(capsys):
    rows = [dict(file='potion', letsgo=1, letsgo_name='Potion'), dict(file='ether', letsgo=2, letsgo_name='Ether')]
    out = items.plan(['None', 'Potion', 'Ether'], ['item_0001^j'], rows)
    assert list(out) == ['potion']
    assert 'items: 1 of 2 not made: ether' in capsys.readouterr().out


def test_a_move_timeline_that_does_not_read_is_named(tmp_path, capsys):
    seq = tmp_path / effects.WAZA / 'sequence'
    seq.mkdir(parents=True)
    (seq / 'ew001.bseq').write_bytes(b'not a timeline')
    _, not_read = effects.read_timelines(str(tmp_path))
    assert [n['file'] for n in not_read] == ['ew001.bseq']
    assert 'ew001.bseq' in capsys.readouterr().out


def test_an_added_kind_s_cry_that_is_not_made_is_named(tmp_path, capsys):
    class Banks:
        def voice(self, event):
            return 7 if '0808' in event else None

        def wave(self, wid):
            return b'x'
    assert effects.added_cries(Banks(), lambda data, path: True, str(tmp_path)) == [388]
    assert "cries: 1 of 2 not made: 389" in capsys.readouterr().out
