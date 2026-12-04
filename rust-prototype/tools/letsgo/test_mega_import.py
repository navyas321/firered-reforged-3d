"""G1 (MEGA-evolution.md MG-2): the Mega Evolutions importer's table. Without game files it checks the table's own shape
and how a row of Let's Go's personal table is read (a made row); with your Let's Go files (FIRERED_LETSGO_ROMFS) every
Mega's row is checked against its kind's: a Mega is its kind plus 100 base stat points, and its pack exists."""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_pokemon as ilp

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')


def test_the_table_has_fifteen_distinct_megas_of_thirteen_kinds():
    keys = [m[0] for m in ilp.MEGAS]
    assert len(keys) == len(set(keys)) == 15
    assert len({m[1] for m in ilp.MEGAS}) == 13
    # two forms only for the kinds that have two (Charizard, Mewtwo); the stone is named per form
    assert sorted(k for k in keys if k.endswith(('_x', '_y'))) == ['charizard_mega_x', 'charizard_mega_y', 'mewtwo_mega_x', 'mewtwo_mega_y']
    assert len({m[5] for m in ilp.MEGAS}) == 15


def test_a_personal_row_is_read_in_firereds_stat_order(tmp_path):
    row = bytearray(ilp.PERSONAL_SIZE * 3)
    r = 2 * ilp.PERSONAL_SIZE
    row[r:r + 8] = bytes([80, 100, 123, 80, 122, 120, 11, 3])
    row[r + 0x24:r + 0x28] = (240).to_bytes(2, 'little') + (1555).to_bytes(2, 'little')
    path = tmp_path / 'bin' / 'pokelib' / 'personal'
    path.mkdir(parents=True)
    (path / 'personal_total.bin').write_bytes(bytes(row))
    got = ilp.personal_row(str(tmp_path), 2)
    assert got == dict(base=[80, 100, 123, 80, 122, 120], types=['GRASS', 'POISON'], height_m=2.4, weight_kg=155.5)


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_every_mega_is_its_kind_plus_a_hundred_and_has_a_pack():
    for key, base, dex, form, row, stone in ilp.MEGAS:
        mega = ilp.personal_row(ROMFS, row)
        kind = ilp.personal_row(ROMFS, dex)
        assert sum(mega['base']) == sum(kind['base']) + 100, key
        assert os.path.exists(os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm%04d_%02d.gfpak' % (dex, form))), key


def test_the_table_has_eighteen_alolan_forms_keyed_kind_alola():
    assert len(ilp.ALOLAN) == 18 and len({a[0] for a in ilp.ALOLAN}) == 18
    assert all(key == base + '_alola' for key, base, dex, row in ilp.ALOLAN)
    assert len({a[1] for a in ilp.ALOLAN}) == 18 and len({a[3] for a in ilp.ALOLAN}) == 18


@pytest.mark.skipif(not ROMFS or not os.path.isdir(ROMFS), reason="FIRERED_LETSGO_ROMFS is not set: needs your own Let's Go files")
def test_every_alolan_form_has_a_pack_and_types_unlike_its_kinds():
    for key, base, dex, row in ilp.ALOLAN:
        assert os.path.exists(os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm%04d_61.gfpak' % dex)), key
        assert ilp.personal_row(ROMFS, row)['types'] != ilp.personal_row(ROMFS, dex)['types'], key
