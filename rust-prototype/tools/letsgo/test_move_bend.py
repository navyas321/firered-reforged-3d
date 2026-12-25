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
    assert made.not_drawn(e) == ["an emitter's distortion 1 is not read"]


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
    assert not any(k in e['picture'] for k in ('mask', 'shapes', 'tiles', 'drawn')) and 'pictures' not in e
    lost = record([MAP, {'slot': 1}])
    assert made.not_drawn(lost) == ["an emitter's distortion mask is not read"]


def test_its_pictures_are_kept_as_stored_and_it_is_no_open_card(tmp_path):
    os.makedirs(tmp_path / 'pictures')
    for name in ('map', 'disc'):
        Image.new('RGBA', (4, 4), (255, 123, 0, 255)).save(tmp_path / 'pictures' / (name + '.png'))
    e = record([MAP, MASK], colour_2=[[0.0, 0.0, 0.0, 1.0]])
    files = {'f': [e]}
    info = {'map': lg_particle_same(), 'fmt': 0x0b01}
    made.lay(files, {'f': {'map': info, 'disc': info}}, str(tmp_path))
    made.open_cards(files, str(tmp_path))
    assert e['picture']['file'] == 'pictures/map.png' and e['picture']['linear'] and e['picture']['second']['linear']
    assert 'combine' not in e and 'open_card' not in e and 'said' not in e
    assert made.not_drawn(e) == []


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
    assert 'open' not in made.STAND_INS[63]
