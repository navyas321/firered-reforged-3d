"""A Pokemon's battle size (`battle_m`): its pack's second height in metres, or its row of Let's Go's battle table."""
import os

import pytest

import import_letsgo_pokemon as importer

ROMFS = os.environ.get('FIRERED_LG_ROMFS', r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs')


def test_a_pokemons_battle_size_is_its_packs_second_height_or_the_battle_tables_row():
    assert importer.battle_m((70.0, 81.0, 65.0), {}, 11, 0) == 0.81
    assert importer.battle_m((575.0, 575.0, 575.0), {(95, 0): 2.8}, 95, 0) == 2.8
    assert importer.battle_m(None, {}, 11, 0) is None


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin')), reason="Let's Go's files are not here")
def test_the_games_own_files_give_the_sizes():
    rows = importer.battle_rows(ROMFS)
    assert rows == {(95, 0): 2.8, (103, 1): 3.0, (130, 0): 2.5, (130, 1): 3.0}
    for dex, form, pack, size in ((25, 0, 'pm0025_00', 0.66), (99, 0, 'pm0099_00', 1.19), (143, 0, 'pm0143_00', 1.48),
                                  (130, 0, 'pm0130_00', 2.5), (103, 1, 'pm0103_61', 3.0), (11, 0, 'pm0011_00', 0.81)):
        files = importer.gfpak.read(os.path.join(ROMFS, 'bin', 'archive', 'pokemon', pack + '.gfpak'))
        assert importer.battle_m(importer.pack_heights(files), rows, dex, form) == size, pack
