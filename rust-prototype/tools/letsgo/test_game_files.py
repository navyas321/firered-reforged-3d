import os

import game_files


def test_a_set_variable_names_the_place(monkeypatch, tmp_path):
    monkeypatch.setenv('FIRERED_LG_ROMFS', str(tmp_path))
    assert game_files.named('FIRERED_LG_ROMFS') == str(tmp_path)


def test_without_it_nothing_is_there_to_read(monkeypatch):
    monkeypatch.delenv('FIRERED_LG_ROMFS', raising=False)
    got = game_files.named('FIRERED_LG_ROMFS')
    assert got.endswith('FIRERED_LG_ROMFS') and not os.path.exists(got)
