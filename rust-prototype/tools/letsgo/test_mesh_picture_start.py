"""A mesh's picture lies where its file's set says, whole (reports/stat-rise-design-1228.md, BUG-5e1a7ba6): the start of STAT RISE's glow was
dropped, so its whole cone was lit where the game shows a faint skirt at its foot, and the tongues drowned under it."""
import os

import pytest

from moves import lg_particles, lg_program, made

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
ES008 = os.path.join(ROMFS, 'bin', 'battle', 'waza', 'particle', 'es008', 'es008_up.ptcl')
CLAMP = {'file': 'glow', 'slot': 0, 'wrap': ['clamp', 'clamp']}


def emitter(**more):
    return dict({'mesh': {'pos': []}, 'picture': {'file': 'pictures/glow.png'}}, **more)


def test_a_mesh_pictures_start_goes_into_where_it_is_read():
    e = emitter(slide=[[1, 1, 0, 0.01], [1, 1, 0, 0]], places=[{'slide': [0, -0.01], 'at': [0, 0.7]}, {}])
    made.wear(e, [CLAMP])
    assert e['slide_at'] == [[0.0, -0.7], [0.0, 0.0]]


def test_a_still_mesh_picture_keeps_its_start():
    e = emitter(places=[{'at': [0, -0.6]}])
    made.wear(e, [CLAMP])
    assert e['slide_at'] == [[0.0, 0.6], [0.0, 0.0]] and e['picture']['wrap'] == [['clamp', 'clamp']]


def test_a_mesh_pictures_chance_is_kept():
    e = emitter(slide=[[5, 1, 0, 0.02], [4, 1, 0, 0.03]], places=[{}, {'chance': [0, 1.0]}])
    made.wear(e, [dict(CLAMP, wrap=['repeat', 'repeat']), dict(CLAMP, file='two', slot=1)])
    assert e['slide_chance'] == [[0.0, 0.0], [0.0, 1.0]]


def test_a_wearing_program_that_takes_the_points_alpha_first_is_told():
    assert lg_program.wears_after_points('MAD.F32 R0.x, fragment.attrib[5].w, R0, -fragment.attrib[0].w;\nMUL.F32.SAT R0.x, fragment.attrib[1].w, R0;')
    assert not lg_program.wears_after_points('MUL.F32 R0.x, R2, fragment.attrib[5].w;\nMUL.F32.SAT R0.x, fragment.attrib[0].w, R0;')


@pytest.mark.skipif(not os.path.isfile(ES008), reason="needs the player's Let's Go files")
def test_the_stat_rises_glow_starts_where_its_file_says():
    with open(ES008, 'rb') as f:
        emitters = lg_particles.read(f.read(), places=True)
    glow = next(e for e in emitters if e['name'] == 'glow')
    glow['picture'] = {'file': 'pictures/glow.png'}
    made.wear(glow, [CLAMP])
    assert glow['slide_at'][0] == [0.0, -0.7]
    up = next(e for e in emitters if e['name'] == 'up')
    assert up['erode_points'] and 'erode_points' not in glow
