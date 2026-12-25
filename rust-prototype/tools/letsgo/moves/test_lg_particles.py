"""The particle reader's trails."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from moves import lg_particles  # noqa: E402


def test_a_world_effect_s_stripe_fades_as_its_file_says():
    """Let's Go's wind: the stripe is whole at its head and nothing at its tail; a move's trail waits for its kind to be on."""
    body = bytearray(0x28)
    struct.pack_into('<f', body, lg_particles.TRAILS['EP03'], 18.0)
    struct.pack_into('<2f', body, lg_particles.TRAIL_ENDS['EP03'], 1.0, 0.0)
    for world, alpha in ((True, [[0.0, 1.0], [1.0, 0.0]]), (False, [[0.0, 1.0]])):
        e = dict(life=80)
        lg_particles.trail(e, 'EP03', bytes(body), world)
        assert e['trail']['alpha'] == alpha
