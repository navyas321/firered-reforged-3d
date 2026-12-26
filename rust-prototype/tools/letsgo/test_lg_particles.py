"""The particle reader's trails."""
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from PIL import Image  # noqa: E402
from moves import lg_particles, made  # noqa: E402


def test_a_world_effect_s_stripe_fades_as_its_file_says():
    """Let's Go's wind: the stripe is whole at its head and nothing at its tail; a move's trail waits for its kind to be on."""
    body = bytearray(0x28)
    struct.pack_into('<f', body, lg_particles.TRAILS['EP03'], 18.0)
    struct.pack_into('<2f', body, lg_particles.TRAIL_ENDS['EP03'], 1.0, 0.0)
    for world, alpha in ((True, [[0.0, 1.0], [1.0, 0.0]]), (False, [[0.0, 1.0]])):
        e = dict(life=80)
        lg_particles.trail(e, 'EP03', bytes(body), world)
        assert e['trail']['alpha'] == alpha


def striped(tag, word, world=True):
    body = bytearray(132 if tag == 'EP03' else 44)
    struct.pack_into('<I', body, 0, word)
    struct.pack_into('<f', body, lg_particles.TRAILS[tag], 18.0)
    struct.pack_into('<2f', body, lg_particles.TRAIL_ENDS[tag], 1.0, 0.0)
    e = dict(life=80)
    lg_particles.trail(e, tag, bytes(body), world)
    return e['trail']


def test_a_stripe_says_how_its_picture_lies_and_turns():
    """EP03's first word: 0 and 3 lay the picture across (the program's text), 3 also turns as a ribbon; 2 and EP02 are not traced."""
    for tag, word, lay, facing in (('EP03', 0, 'across', None), ('EP03', 3, 'across', 'ribbon'), ('EP03', 2, None, None), ('EP02', 0, None, None)):
        trail = striped(tag, word)
        assert (trail.get('lay'), trail.get('facing')) == (lay, facing), (tag, word, trail)
    # the wind's: its two ends, its lie and its turn together
    assert striped('EP03', 3)['alpha'] == [[0.0, 1.0], [1.0, 0.0]]
    # a move's stripe of word 0 lies across as a world's does (EMBER's, SOLAR BEAM's, CALM MIND's kind); its turn by a formula and
    # its two ends' alpha stay as they were
    move = striped('EP03', 0, world=False)
    assert (move.get('lay'), move['alpha']) == ('across', [[0.0, 1.0]]), move
    assert 'lay' not in striped('EP03', 3, world=False)


def test_a_trail_lying_across_is_solid_where_its_sides_are(tmp_path):
    """Its picture's left and right are then the strip's sides and its top the head: a solid top at a head that fades is not seen."""
    for name, box, solid in (('side', (0, 0, 1, 8), True), ('top', (2, 0, 6, 1), False)):
        picture = Image.new('RGBA', (8, 8), (255, 255, 255, 0))
        picture.paste((255, 255, 255, 255), box)
        picture.save(tmp_path / (name + '.png'))
        e = {'picture': {'file': name + '.png'}, 'trail': {'lay': 'across', 'alpha': [[0.0, 0.0], [1.0, 1.0]]}}
        made.square_ends({'f': [e]}, str(tmp_path))
        assert bool(e['trail'].get('solid_edge')) == solid, name
