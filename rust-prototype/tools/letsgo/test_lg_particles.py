"""The particle reader's trails."""
import math
import os
import pytest
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from PIL import Image  # noqa: E402
from moves import lg_particles, lg_program, made  # noqa: E402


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


def born(shape, count, parts):
    block = bytearray(0xb00)
    block[0x838], block[0x83d] = shape, parts
    struct.pack_into('<f', block, 0x800, count)
    return lg_particles.emitter('e', bytes(block))


def test_a_ball_in_equal_parts_bears_one_particle_to_each_part(monkeypatch):
    """Shape 6 is a ball in equal parts and 0x83d how many: one emission bears one particle at each, the count word does not multiply it
    (a reading: JUMP KICK's twenty rays; Brilliant Diamond's twins equal the byte in 49 of 110 pairs, the count word in 25)."""
    e = born(6, 5.0, 20)
    assert e['count'] == 20.0 and e['sphere_parts'] == 20
    assert born(4, 5.0, 20)['count'] == 5.0
    for parts in (0, 1):
        assert born(6, 5.0, parts)['count'] == 5.0 and 'sphere_parts' not in born(6, 5.0, parts)
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'sphere_parts'})
    assert born(6, 5.0, 20)['count'] == 5.0 and 'sphere_parts' not in born(6, 5.0, 20)


def test_sphere_parts_is_a_drawn_word():
    move = {'steps': [{'do': 'particle', 'file': 'f'}], 'unread': []}
    assert made.lacks(move, {'f': [{'sphere_parts': 20, 'count': 20.0}]}, {}) == []


def test_a_card_that_stands_by_the_camera_s_yaw_and_turns_by_nothing_stands_upright():
    """0x8aa 7 (FLY's line, the pillars): its program turns the card about the upright by the camera's yaw, plus its own angles."""
    def read(born=(0.0, 0.0, 0.0), chance=(0.0, 0.0, 0.0), emitter=(0.0, 0.0, 0.0)):
        block, _ = born_card(7, born, chance)
        struct.pack_into('<3f', block, 0x788, *emitter)
        return lg_particles._motion(bytes(block))
    assert read()['draw'] == 'upright'
    # the program adds the card's own angles to the camera's yaw and reads no turn of the emitter's (PSYBEAM's lines_Copy1)
    assert read(emitter=(1.571, 0.0, 0.0))['draw'] == 'upright'
    for turned in ({'born': (0.0, 1.0, 0.0)}, {'chance': (0.0, 3.14, 0.0)}):
        assert 'draw' not in read(**turned)     # turned from the camera's yaw by its own angles: not built, the card faces the eye


def born_card(stand, born, chance=(0.0, 0.0, 0.0), mesh=False):
    block = bytearray(0xb00)
    block[0x8aa] = stand
    block[0x8b0:0x8b3] = b'\x01\x01\x01'     # turns about all three axes (BUG-5e1a7c27)
    struct.pack_into('<3f', block, 0x700, *born)
    struct.pack_into('<3f', block, 0x710, *chance)
    e = {'mesh': {}} if mesh else {}
    return block, e


def test_a_standing_card_is_born_turned_by_its_three_angles():
    """PSYBEAM's glow (BUG-5e1a7bfd, design part D): a card in its emitter's plane (0x8aa 3) is born turned by its block's angles at
    0x700, by chance at 0x710."""
    for stand in (3, 4):
        block, e = born_card(stand, (1.5708, 1.5708, 0.0))
        assert lg_particles.born_turned(e, block)['turn3'] == [[1.5708, 0.0], [1.5708, 0.0], [0.0, 0.0]]
    block, e = born_card(3, (1.5708, 1.5708, 0.0), (0.0, 0.5, 0.0))
    assert lg_particles.born_turned(e, block)['turn3'][1] == [1.8208, 0.2746]
    for stand, born in ((3, (0.0, 0.0, 0.0)), (0, (1.5708, 1.5708, 0.0))):
        block, e = born_card(stand, born)
        assert 'turn3' not in lg_particles.born_turned(e, block)
    # a flat card by chance alone keeps its lie (DARK PULSE's pool on the ground, 0x710 a whole turn about all three)
    block, e = born_card(4, (0.0, 0.0, 0.0), (6.2832, 6.2832, 6.2832))
    assert 'turn3' not in lg_particles.born_turned(e, block)
    block, e = born_card(3, (0.0, 0.0, 0.7))
    e['rotation'] = 0.7
    assert lg_particles.born_turned(e, block) == {'rotation': 0.7}
    block, e = born_card(3, (1.5708, 0.0, 3.1416), mesh=True)
    assert 'turn3' not in lg_particles.born_turned(e, block)


def test_a_mesh_born_turned_about_x_and_z_keeps_both():
    block, e = born_card(3, (1.5708, 0.0, 3.1416), mesh=True)
    assert lg_particles.own_turn(e, bytes(block))['turn3'] == [[1.5708, 0.0], [0.0, 0.0], [3.1416, 0.0]]


def along_its_flight(switch, word=1.2, size=(10.0, 28.9), push=10.0):
    block, _ = born_card(5, (0.0, 0.0, 0.0))
    struct.pack_into('<3f', block, 0x9c0, size[0], size[1], 1.0)
    struct.pack_into('<f', block, 0x968, push)
    struct.pack_into('<f', block, 0x5f0, word)
    block[0x9da] = switch
    return lg_particles._motion(bytes(block))


def test_a_card_along_its_flight_lengthens_by_its_speed():
    """BUG-5e1a7bb2 (SWORDS DANCE's streaks short): the program moves each corner of a card that stands along its flight by the
    speed x the word at 0x5f0, so the card is its own length and 2 x word frames of its flight."""
    e = along_its_flight(1)
    assert e['draw'] == 'stretched' and e['stretch'] == [1.0, 2.4]


def test_a_speed_word_with_its_switch_off_says_nothing():
    assert 'stretch' not in along_its_flight(0)


def test_a_square_or_wide_card_that_flies_is_drawn_long_along_its_flight_too():
    """HYPER BEAM's lines (10 x 10, flying 200) and EXPLOSION's (4 x 2): the program lengthens any card that stands along its flight;
    one at rest keeps facing the eye."""
    for size in ((10.0, 10.0), (4.0, 2.0)):
        e = along_its_flight(1, size=size)
        assert e['draw'] == 'stretched' and e['stretch'] == [1.0, 2.4]
    still = along_its_flight(1, size=(10.0, 10.0), push=0.0)
    assert 'draw' not in still and 'stretch' not in still
    assert 'draw' not in along_its_flight(0, size=(10.0, 10.0))


def _players(tilt, v):
    """`v` turned as the player turns it: about z, then x, then y."""
    a, b, c = tilt
    x, y, z = v
    x, y = x * math.cos(c) - y * math.sin(c), x * math.sin(c) + y * math.cos(c)
    y, z = y * math.cos(a) - z * math.sin(a), y * math.sin(a) + z * math.cos(a)
    x, z = x * math.cos(b) + z * math.sin(b), z * math.cos(b) - x * math.sin(b)
    return [x, y, z]


def _emitter_turned(x, y, z):
    block = bytearray(0x900)
    struct.pack_into('<3f', block, lg_particles.TURN, x, y, z)
    return lg_particles.turned({'direction': [0.0, 1.0, 0.0]}, bytes(block))


def test_an_emitter_turned_about_x_and_then_z_is_written_in_the_players_order():
    """The stat fall's ring (BUG-5e1a7ba6): a quarter back about x, then half round about z, runs its line down."""
    e = _emitter_turned(-1.5708, 0.0, 3.1416)
    assert e['tilt'] == [1.5708, 3.1416, 0.0]
    assert _players(e['tilt'], [0, 0, 1]) == pytest.approx([0, -1, 0], abs=1e-4)
    assert e['direction'] == [0.0, 0.0, -1.0]
    # SCRATCH's hit: the slash leans in the picture's plane and the shock lies square across it.
    shock = _emitter_turned(1.5708, 1.5708, 0.5236)
    assert _players(shock['tilt'], [0, 1, 0]) == pytest.approx([0.866, 0.5, 0], abs=1e-3)
    slash = _emitter_turned(1.5708, 0.0, 0.5236)
    assert _players(slash['tilt'], [0, 0, 1]) == pytest.approx([0.5, -0.866, 0], abs=1e-3)


def test_an_emitter_turned_about_one_axis_keeps_its_row():
    for turn in ((-1.5708, 0.0, 0.0), (0.0, 3.1416, 0.0), (0.3, 0.2, 0.0)):
        assert _emitter_turned(*turn)['tilt'] == pytest.approx(list(turn), abs=1e-6)


def test_the_stat_falls_rings_are_born_from_their_emitter_down():
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('the Let\'s Go files are not named (FIRERED_LETSGO_ROMFS)')
    for folder, name, up in (('es009', 'es009_down.ptcl', -1.0), ('es008', 'es008_up.ptcl', 1.0)):
        path = os.path.join(romfs, 'bin', 'battle', 'waza', 'particle', folder, name)
        ring = next(e for e in lg_particles.read(open(path, 'rb').read()) if e['name'] == 'ring')
        assert _players(ring['tilt'], [0, 0, 1]) == pytest.approx([0, up, 0], abs=1e-4)


def test_swords_dances_dust_lengthens_by_its_speed():
    romfs = os.environ.get('FIRERED_LETSGO_ROMFS')
    if not romfs:
        pytest.skip('the Let\'s Go files are not named (FIRERED_LETSGO_ROMFS)')
    def read(name):
        path = os.path.join(romfs, 'bin', 'battle', 'waza', 'particle', 'ew014', name)
        return {e['name']: e for e in lg_particles.read(open(path, 'rb').read())}
    up = read('ew014_up.ptcl')
    assert [up[n].get('stretch') for n in ('dust', 'kona_up', 'kona_up_Copy1')] == [[1.0, 2.4], [1.0, 0.4], [1.0, 1.0]]
    assert 'stretch' not in read('ew014_hitA.ptcl')['dust']
    beam = os.path.join(romfs, 'bin', 'battle', 'waza', 'particle', 'ew063', 'ew063_beam.ptcl')
    tubu = next(e for e in lg_particles.read(open(beam, 'rb').read()) if e['name'] == 'tubu')
    assert (tubu['draw'], tubu['stretch']) == ('stretched', [1.0, 4.0])


def test_a_field_magnet_is_read_with_its_point_and_axes():
    """TOXIC's `FMAG` (BUG-ad706e76): the axes at bytes 1 to 3, the power at 4, the point from 8."""
    field = bytes([0, 1, 1, 0]) + struct.pack('<4f', 0.0035, 0.0, 400.0, 20.0) + bytes(8)
    assert lg_particles.magnet({}, field) == {'magnet': [0.0035, 0.0, 400.0, 20.0, 1, 1, 0]}
    assert lg_particles.magnet({}, bytes(28)) == {}


def _child(once):
    block = bytearray(lg_particles.BLOCK)
    block[lg_particles.ONCE] = once
    struct.pack_into('<i', block, 0x7fc, 2)
    struct.pack_into('<i', block, 0x808, 1)
    e = lg_particles.emitter('e', bytes(block))
    lg_particles.child(e, bytes(block), 0, 32, [8, 6, 8])
    return e


def test_a_child_marked_once_fires_for_its_own_duration():
    """BUG-5e1a7c2f (FIRE SPIN): one glow to a band, not fifteen: a child marked once keeps its own Duration."""
    assert _child(1)['duration'] == 2


def test_a_child_not_marked_once_goes_on_for_its_parents_life():
    assert _child(0)['duration'] == 32


def test_a_circle_in_equal_parts_says_its_parts_with_no_speed_out():
    """BUG-5e1a7c27 (DIG's heap stood by chance): a circle in equal parts says so whether or not it flies out."""
    def of(parts, out):
        b = bytearray(lg_particles.BLOCK)
        b[0x838] = 2
        struct.pack_into('<i', b, 0x880, parts)
        struct.pack_into('<f', b, 0x800, 1.0)
        struct.pack_into('<f', b, 0x97c, out)
        return lg_particles.emitter('e', bytes(b))
    e = of(5, 0.0)
    assert e['count'] == 5.0 and e.get('parts') == 5 and 'outward' not in e
    e = of(5, 1.5)
    assert e['parts'] == 5 and e['outward'] == 1.5
    assert 'parts' not in of(1, 0.0) and 'parts' not in of(1, 1.5)


_RIM = '''POW.F32 R2.x, R2.x, fragment.attrib[4].y;
MUL.F32 R1.x, R2, fragment.attrib[5].y;
MAD.F32 result_color0.xyz, fragment.attrib[1], R1.x, R0;
'''
_SELF = '''MAD.F32 R1.xyz, fragment.attrib[0], -R0, fragment.attrib[0];
MAD.F32 R0.xyz, fragment.attrib[0], R0, R1;
'''


def _programmed(fragment, vertex='LDC.F32X4 R0.xyz, buf6[1664];', floats=()):
    b = bytearray(lg_particles.BLOCK)
    for at, v in floats:
        struct.pack_into('<f', b, at, v)
    made = {'combine': 'add', 'mix': True}
    lg_particles.rimmed(made, bytes(b), [(vertex, fragment)])
    return made


def test_a_program_that_adds_its_second_colour_by_the_rim_says_so():
    """BUG-5e1a7c2f: FIRE SPIN's bands are white-hot where they turn edge on."""
    floats = [(0x5cc, 1.0), (0x680, 1.0), (0x684, 2.5)]
    assert _programmed('LDC.F32X4 R2.zw, buf6[1472];\n' + _RIM, floats=floats)['lit_rim'] == [0.0, 1.0, 1.0, 2.5]
    assert lg_program.adds_rim(_RIM) and not lg_program.adds_rim('MUL.F32 R0.w, R0, R1;')
    unknown = _programmed(_RIM, floats=floats)
    assert 'lit_rim' not in unknown and unknown['unread'] == ['rim']


def test_a_program_that_mixes_its_first_colour_with_itself_takes_no_colour_of_its_pictures():
    made = _programmed(_SELF)
    assert made['combine'] == 'colour' and 'mix' not in made
    assert _programmed('MUL.F32 R0.w, R0, R1;')['combine'] == 'add'


def test_the_rim_is_a_drawn_word():
    move = {'steps': [{'do': 'particle', 'file': 'f'}], 'unread': []}
    assert made.lacks(move, {'f': [{'lit_rim': [0, 1, 1, 2.5]}]}, {}) == []
