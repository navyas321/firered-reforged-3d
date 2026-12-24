"""Let's Go's particle files: what an emitter's block of numbers says."""
import struct

import lg_particle
from moves import lg_particles


def one_emitter(switch, distance):
    def section(tag, size, child=None, data=0x20):
        none = 0xFFFFFFFF
        return tag.encode() + struct.pack('<IIIIIIHH', size, none if child is None else child, none, none, data, 0, 0, 0)
    block = bytearray(lg_particles.BLOCK)
    block[0x994] = switch
    struct.pack_into('<2f', block, 0x9dc, 50.0, distance)
    d = bytearray(0x40) + section('ESET', 0x40, child=0x20, data=0x100) + section('EMTR', 0x20 + lg_particles.BLOCK) + block
    d[0:4] = b'VFXB'
    return bytes(d)


def test_an_emitter_says_whether_it_fades_by_depth():
    """A mist's program fades by the scene's depth behind it, switched by the emitter's byte 0x994 = 2; the distance, in Let's Go's
    hundredths of a cell, is the second float at 0x9dc."""
    assert lg_particle.read(one_emitter(2, 100.0))['emitters'][0]['soft'] == 1.0
    assert lg_particle.read(one_emitter(2, 50.0))['emitters'][0]['soft'] == 0.5
    assert 'soft' not in lg_particle.read(one_emitter(0, 100.0))['emitters'][0]
