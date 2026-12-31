"""A Pokemon's battle size (`battle_m`): its pack's second height in metres, or its row of Let's Go's battle table."""
import os

import pytest

import import_letsgo_pokemon as importer

ROMFS = os.environ.get('FIRERED_LG_ROMFS', r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs')


def test_a_pokemons_battle_size_is_its_packs_second_height_or_the_battle_tables_row():
    assert importer.battle_m((70.0, 81.0, 65.0), {}, 11, 0) == 0.81
    assert importer.battle_m((575.0, 575.0, 575.0), {(95, 0): 2.8}, 95, 0) == 2.8
    assert importer.battle_m(None, {}, 11, 0) is None


def test_a_species_without_a_row_takes_its_base_forms():
    rows = {(25, 0): [1, 4] + [0] * 6 + [4, 5, 4, 4, 4]}
    held = ['ba20_buturi01', 'ba20_buturi02', 'ba21_tokusyu01']
    assert importer.motions_of(rows, 25, 1, held) == importer.motions_of(rows, 25, 0, held)
    assert importer.motions_of(rows, 25, 0, held)[:2] == ['ba20_buturi02', 'ba21_tokusyu01']
    assert importer.motions_of(rows, 25, 0, held)[9] == '', 'a clip the model does not hold is not named'
    assert importer.motions_of(rows, 26, 0, held) is None


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin')), reason="Let's Go's files are not here")
def test_every_slot_a_row_names_is_a_clip_the_model_holds():
    """151 of 151: each species' row of 13 names only clips its own pack has."""
    rows = importer.motion_rows(ROMFS)
    for dex in range(1, 152):
        pack = os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm%04d_00.gfpak' % dex)
        files = importer.gfpak.read(pack)
        held = importer.anim_names.file_indexes(files, importer.gfpak.name_hashes(pack))
        assert '' not in importer.motions_of(rows, dex, 0, held), dex
    assert rows[(25, 0)][3] == 1, "PIKACHU's 33 is its buturi02"
    assert rows[(76, 0)][8] == 4, "GOLEM's 38 is its tokusyu01"


@pytest.mark.skipif(not os.path.isdir(os.path.join(ROMFS, 'bin')), reason="Let's Go's files are not here")
def test_the_games_own_files_give_the_sizes():
    rows = importer.battle_rows(ROMFS)
    assert rows == {(95, 0): 2.8, (103, 1): 3.0, (130, 0): 2.5, (130, 1): 3.0}
    for dex, form, pack, size in ((25, 0, 'pm0025_00', 0.66), (99, 0, 'pm0099_00', 1.19), (143, 0, 'pm0143_00', 1.48),
                                  (130, 0, 'pm0130_00', 2.5), (103, 1, 'pm0103_61', 3.0), (11, 0, 'pm0011_00', 0.81)):
        files = importer.gfpak.read(os.path.join(ROMFS, 'bin', 'archive', 'pokemon', pack + '.gfpak'))
        assert importer.battle_m(importer.pack_heights(files), rows, dex, form) == size, pack
