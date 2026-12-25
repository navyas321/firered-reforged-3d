"""Let's Go's particle files: what an emitter's block of numbers says."""
import struct

import lg_particle
from moves import lg_particles


def one_emitter(switch, distance, near=None):
    def section(tag, size, child=None, data=0x20):
        none = 0xFFFFFFFF
        return tag.encode() + struct.pack('<IIIIIIHH', size, none if child is None else child, none, none, data, 0, 0, 0)
    block = bytearray(lg_particles.BLOCK)
    block[0x994] = switch
    struct.pack_into('<f', block, 0x5f4, distance)
    struct.pack_into('<f', block, 0x9e0, 50.0)       # (another number: in every block of the game, soft or not)
    if near:
        block[0x996] = 1
        struct.pack_into('<2f', block, 0x5d0, *near)
    d = bytearray(0x40) + section('ESET', 0x40, child=0x20, data=0x100) + section('EMTR', 0x20 + lg_particles.BLOCK) + block
    d[0:4] = b'VFXB'
    return bytes(d)


def test_an_emitter_says_whether_it_fades_by_depth():
    """A mist's program fades by the scene's depth behind it, switched by the emitter's byte 0x994 = 2; the distance, in
    centimetres, is the float at 0x5f4 (never 0 where the switch is on; the float at 0x9e0 is another thing)."""
    assert lg_particle.read(one_emitter(2, 150.0))['emitters'][0]['soft'] == 1.5
    assert lg_particle.read(one_emitter(2, 10.0))['emitters'][0]['soft'] == 0.1
    assert 'soft' not in lg_particle.read(one_emitter(0, 150.0))['emitters'][0]


def test_an_emitter_says_where_it_melts_near_the_lens():
    """Byte 0x996 = 1: the card goes away between the two distances at 0x5d0 and 0x5d4, in centimetres."""
    assert lg_particle.read(one_emitter(2, 150.0, near=(20.0, 50.0)))['emitters'][0]['near_fade'] == [0.2, 0.5]
    assert 'near_fade' not in lg_particle.read(one_emitter(2, 150.0))['emitters'][0]


def test_the_scenes_smoke_is_soft_in_the_games_own_files():
    """With your own Let's Go files (FIRERED_LETSGO_ROMFS): BILL's smoke thins by what stands behind it, over 1.5 m."""
    import os
    import pytest
    import import_letsgo_trade as trade
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('FIRERED_LETSGO_ROMFS is not set')
    found = {}
    for name in ('ev0330_SlideSmoke', 'ev0330_FadeSmoke', 'ev0330_ImpactSmoke'):
        with open(os.path.join(romfs, trade.DEMO, 'res', 'effect', 'ev0330_masaki', 'particle', name + '.ptcl'), 'rb') as f:
            found.update({e['name']: e.get('soft') for e in lg_particle.read(f.read())['emitters']})
    assert [found[n] for n in ('smoke_back', 'center_main', 'yoin_smoke_R', 'sita', 'smoke_C', 'wind_', 'line_add', 'light')] == [
        1.5, 1.5, 1.5, 1.5, 1.5, 1.0, None, None]


def test_an_emitter_whose_first_picture_only_shifts_its_second_says_so(monkeypatch):
    monkeypatch.setattr(lg_particle, 'slot_of', lambda block, k, names, sizes: {'slot': k, 'picture': 'p%d' % k} if k < block[0x700] else None)

    def made(mark, pictures):
        d = bytearray(one_emitter(0, 100.0))
        at = len(d) - lg_particles.BLOCK
        d[at + 0x908], d[at + 0x700] = mark, pictures
        return lg_particle.read(bytes(d))['emitters'][0]
    assert made(2, 2)['shifts'] is True
    assert 'shifts' not in made(2, 1) and 'shifts' not in made(1, 2)
