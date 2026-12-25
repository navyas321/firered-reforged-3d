"""Let's Go's distortion emitters (0x908 = 1): read as parts that bend what is behind them, never painted. Made-up data only."""
import os
import struct

from PIL import Image

import lg_particle
from moves import lg_particles, made
from test_move_particles import block


def bending(mark=1, more=()):
    floats = [(0x100, 2.0), (0x104, 1.5)]
    floats += [(0x680 + 4 * i, v) for i, v in enumerate((0.05, 0, 0, 0.0, 1.0, 0, 0, 0.875))]
    return block(floats=floats + list(more), ints=[(0x74, 2)], bytes_=[(0x908, mark), (0x909, 1)])


def test_a_distortion_emitter_reads_its_strength_its_keys_and_its_mask():
    e = lg_particles.emitter('blur', bending())
    assert (e['bend'], e['bend_reach'], e['bend_masked']) == ([2.0, 1.5], 25.0, True)
    assert [[t, round(v, 2)] for t, v in e['bend_over']] == [[0.0, 0.05], [0.875, 1.0]]
    assert not e.get('unread') and not made.not_drawn(e)


def test_the_other_marks_are_no_distortion_of_the_scene():
    assert 'bend' not in lg_particles.emitter('water', bending(2))
    assert 'bend' not in lg_particles.emitter('plain', bending(0))
    assert lg_particles.emitter('new', bending(3))['unread'] == ['distortion 3']


def test_a_distortion_that_is_not_read_as_one_keeps_the_move_from_being_made(monkeypatch):
    monkeypatch.setattr(lg_particles, 'ON', lg_particles.ON - {'bend'})
    e = lg_particles.emitter('blur', bending())
    assert 'bend' not in e and e['unread'] == ['distortion 1']
    assert made.not_drawn(e) == {"an emitter's distortion 1 is not read"}


def record(slots, **more):
    e = dict(lg_particles.emitter('blur', bending()), **more)
    return made.merge({}, {'f': [e]}, {'x/f': {'emitters': [{'name': 'blur', 'slots': slots}]}})['files']['f'][0]


MAP = {'file': 'map', 'slot': 0, 'wrap': ['clamp', 'clamp']}
MASK = {'file': 'disc', 'slot': 1, 'wrap': ['clamp', 'clamp'], 'repeat': [2, 1]}


def test_its_second_picture_is_its_mask_and_no_other_picture_rule_touches_it():
    e = record([MAP, MASK])
    assert e['picture']['second']['file'] == 'pictures/disc.png'
    assert e['picture']['wrap'] == [['clamp', 'clamp'], ['clamp', 'clamp']]
    assert [k[:2] for k in e['slide']] == [[1.0, 1.0], [2.0, 1.0]]
    assert not any(k in e['picture'] for k in ('mask', 'shapes', 'tiles', 'drawn'))
    lost = record([MAP, {'slot': 1}])
    assert made.not_drawn(lost) == {"an emitter's distortion mask is not read"}


def test_its_pictures_are_kept_as_stored_and_it_is_no_open_card(tmp_path):
    os.makedirs(tmp_path / 'pictures')
    for name in ('map', 'disc'):
        Image.new('RGBA', (4, 4), (255, 123, 0, 255)).save(tmp_path / 'pictures' / (name + '.png'))
    e = record([MAP, MASK])
    files = {'f': [e]}
    info = {'map': lg_particle_same(), 'fmt': 0x0b01}
    made.lay(files, {'f': {'map': info, 'disc': info}}, str(tmp_path))
    made.open_cards(files, str(tmp_path))
    assert e['picture']['file'] == 'pictures/map.png' and e['picture']['linear'] and e['picture']['second']['linear']
    assert 'combine' not in e and 'open_card' not in e and 'said' not in e
    assert not made.not_drawn(e)


def lg_particle_same():
    return made.SAME


def test_a_picture_no_move_holds_is_taken_from_the_scenes_the_moves_own_first(tmp_path, monkeypatch):
    monkeypatch.setattr(lg_particle, 'walk', lambda data, at: data)
    monkeypatch.setattr(lg_particle, 'flatten', lambda data: [{'tag': 'GTNT', 'data': data}])
    monkeypatch.setattr(lg_particle, 'texture_names', lambda data, table: {int(n): 'p' + n for n in data.decode().split()})
    for rel, ids in (('moves/a.ptcl', '1'), ('scenes/b/x.ptcl', '1 2'), ('scenes/c/y.ptcl', '2')):
        os.makedirs(tmp_path / os.path.dirname(rel), exist_ok=True)
        (tmp_path / rel).write_text(ids)
    found = made.holders(str(tmp_path / 'moves'), {1, 2}, str(tmp_path / 'scenes'))
    assert {i: os.path.relpath(p, tmp_path).replace('\\', '/') for i, (p, _n) in found.items()} == {1: 'moves/a.ptcl', 2: 'scenes/b/x.ptcl'}
    assert made.holders(str(tmp_path / 'moves'), {2}, str(tmp_path / 'none')) == {}


def test_hyper_beams_screen_cards_are_no_longer_switched_off():
    assert 'open' not in made.STAND_INS.get(63, {})


THIRD = {'file': 'grain', 'slot': 2, 'wrap': ['repeat', 'repeat']}


def joined(tmp_path, slots, said, masked=True, **more):
    """A bend emitter's record after `lay`: its mask's alpha is 0.4, its colour 0.1 grey; the third picture's red is 0.3."""
    os.makedirs(tmp_path / 'pictures', exist_ok=True)
    for name, pixel in (('map', (200, 100, 0, 51)), ('disc', (26, 26, 26, 102)), ('grain', (77, 0, 0, 255))):
        Image.new('RGBA', (4, 4), pixel).save(tmp_path / 'pictures' / (name + '.png'))
    e = record(slots, said=said, bend_masked=masked, **more)
    made.lay({'f': [e]}, {'f': {n: {'map': made.SAME, 'fmt': 0x0b01} for n in ('map', 'disc', 'grain')}}, str(tmp_path))
    return e


def pixel(tmp_path, one):
    with Image.open(tmp_path / one['file']) as img:
        return img.convert('RGBA').getpixel((1, 1))


def near(a, b):
    return abs(a - b * 255) <= 2


CONFUSION = {'_AlphaTexture1BlendType': 0, '_AlphaTexture2BlendType': 1, '_AlphaTexture2Channel': 1}


def test_a_balls_alpha_is_its_pictures_joined_and_its_shift_goes_by_their_product(tmp_path):
    e = joined(tmp_path, [MAP, MASK, THIRD], CONFUSION)
    assert near(pixel(tmp_path, e['picture']['second'])[3], 0.7) and near(pixel(tmp_path, e['picture']['scale'])[3], 0.12)
    assert 'pictures' not in e and 'said' not in e


def test_a_rings_shift_is_not_masked_and_its_alpha_is_the_same(tmp_path):
    e = joined(tmp_path, [MAP, MASK, THIRD], CONFUSION, masked=False)
    assert near(pixel(tmp_path, e['picture']['second'])[3], 0.7) and 'scale' not in e['picture']


def test_an_alpha_over_one_is_cut_only_at_the_end(tmp_path):
    # TELEPORT: (first + 1) times the second: 1.4 times 0.3
    e = joined(tmp_path, [MAP, MASK, THIRD], {'_AlphaTexture1BlendType': 1, '_AlphaTexture2BlendType': 0, '_AlphaTexture2Channel': 1})
    assert near(pixel(tmp_path, e['picture']['second'])[3], 1.4 * 77 / 255)


def test_a_glass_keeps_its_own_pictures_colour_for_the_two_colours(tmp_path):
    # AQUA JET: the scene plus the picture's colour, taken from the second colour to the first
    e = joined(tmp_path, [MAP, MASK], {'_AlphaTexture1BlendType': 1, '_ColorTexture1BlendType': 1},
               colour=[[0.0, 0.676, 1.0, 1.0]], colour_2=[[0.0, 0.0, 0.0, 0.187]])
    assert e['combine'] == 'mix' and pixel(tmp_path, e['picture']['second'])[:3] == (26, 26, 26)
    assert pixel(tmp_path, e['picture']['second'])[3] == 255 and near(pixel(tmp_path, e['picture']['scale'])[3], 0.4)


def test_a_map_whose_alpha_channel_says_whole_is_kept_whole(tmp_path):
    # STEALTH ROCK's rocks: the map's own alpha does not scale the shift.
    e = joined(tmp_path, [MAP, MASK], {'_AlphaTexture0Channel': 2})
    assert pixel(tmp_path, e['picture']) == (200, 100, 0, 255)


def shifting(more=()):
    """A made-up emitter marked 0x908 = 2: the first picture shifts where the second is read."""
    floats = [(0x100, 0.2), (0x104, 0.1)] + [(0x680 + 4 * i, v) for i, v in enumerate((0.5, 0, 0, 0.0, 1.0, 0, 0, 1.0))]
    return block(floats=floats + list(more), ints=[(0x74, 2)], bytes_=[(0x908, 2), (0x909, 1)])


def shifted_record(slots):
    e = lg_particles.emitter('wave', shifting())
    return made.merge({}, {'f': [e]}, {'x/f': {'emitters': [{'name': 'wave', 'slots': slots}]}})['files']['f'][0]


RED = {'file': 'flow', 'slot': 0, 'wrap': ['repeat', 'repeat'], 'repeat': [1, 3]}
SEEN = {'file': 'smoke', 'slot': 1, 'wrap': ['clamp', 'clamp'], 'repeat': [2, 1]}


def test_a_shifting_emitter_is_no_distortion_of_the_scene_and_reads_its_strength():
    e = lg_particles.emitter('wave', shifting())
    assert 'bend' not in e and not e.get('unread')
    assert [round(v, 2) for v in e['shift']] == [0.2, 0.1]
    assert [[t, v] for t, v in e['bend_over']] == [[0.0, 0.5], [1.0, 1.0]]
    assert not made.not_drawn(e)


def test_what_is_seen_is_the_second_picture_and_the_first_only_shifts_it():
    e = shifted_record([RED, SEEN])
    assert e['picture']['file'] == 'pictures/smoke.png' and e['picture']['second']['file'] == 'pictures/flow.png'
    assert e['picture']['wrap'] == [['clamp', 'clamp'], ['repeat', 'repeat']]
    assert [k[:2] for k in e['slide']] == [[2.0, 1.0], [1.0, 3.0]]
    assert not any(k in e['picture'] for k in ('mask', 'shapes', 'tiles'))


def test_the_shifting_map_is_kept_as_sampled_and_never_painted(tmp_path):
    os.makedirs(tmp_path / 'pictures')
    for name in ('flow', 'smoke'):
        Image.new('RGBA', (4, 4), (255, 0, 0, 255)).save(tmp_path / 'pictures' / (name + '.png'))
    e = shifted_record([RED, SEEN])
    made.lay({'f': [e]}, {'f': {n: {'map': made.SAME, 'fmt': 0x0b01} for n in ('flow', 'smoke')}}, str(tmp_path))
    assert e['picture']['second']['linear'] and 'pictures' not in e and 'said' not in e
    assert not made.not_drawn(e)


def test_a_shifting_emitter_with_one_picture_is_left_as_it_was():
    e = shifted_record([RED])
    assert 'shift' not in e and e['picture']['file'] == 'pictures/flow.png'
