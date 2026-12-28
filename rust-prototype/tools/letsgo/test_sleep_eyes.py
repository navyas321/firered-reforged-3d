"""OWNER 12-28 (D-2017): a Pokemon asleep shows its eyes closed. The closed cell is the pack's own eye clip's (eye_steps.closed_steps);
a pack with no such clip has no cell to shut to, and is named here. With your own Let's Go files (FIRERED_LETSGO_ROMFS)."""
import glob
import os

import pytest

import eye_steps
import gfpak

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS')
# No eye clip in the pack, so the model sleeps as it stands: CATERPIE, BUTTERFREE (and its female), KAKUNA, BEEDRILL (and Mega), ZUBAT (and
# its female; it has no eyes), PARAS, VENONAT, VENOMOTH, ABRA (its eyes are always shut), STARYU, STARMIE, KABUTO.
NO_EYE_CELLS = ['pm0010_00', 'pm0012_00', 'pm0012_01', 'pm0014_00', 'pm0015_00', 'pm0015_51', 'pm0041_00', 'pm0041_01', 'pm0047_00',
                'pm0048_00', 'pm0049_00', 'pm0063_00', 'pm0120_00', 'pm0121_00', 'pm0140_00']


@pytest.mark.skipif(not ROMFS, reason='FIRERED_LETSGO_ROMFS is not set')
def test_every_kind_but_the_named_ones_has_a_closed_eye_cell():
    packs = sorted(glob.glob(os.path.join(ROMFS, 'bin', 'archive', 'pokemon', 'pm0*.gfpak')))
    none = [os.path.basename(p)[:-6] for p in packs if not eye_steps.closed_steps(gfpak.read(p), gfpak.name_hashes(p), absolute=True)]
    assert [n for n in none if n != 'pm0000_00'] == NO_EYE_CELLS
