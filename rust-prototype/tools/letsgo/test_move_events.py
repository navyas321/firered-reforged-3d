"""The send-out, the recall and the faint (Let's Go's ee4xx and ee6xx) read and made as moves are (moves/events.py). The tests of
the game's own files run where they are; the made-up ones everywhere."""
import os
import struct

import pytest

from moves import form, lg
from test_move_lg import f, record, timeline

WAZA = os.path.join(os.environ.get('FIRERED_LG_ROMFS', r'C:\Users\navya\Downloads\workspace\firered-build\lg-work\romfs'), 'bin', 'battle', 'waza')
there = pytest.mark.skipif(not os.path.isdir(WAZA), reason="Let's Go's files are not here")


def of(stem):
    with open(os.path.join(WAZA, 'sequence', stem + '.bseq'), 'rb') as h:
        return lg.read(h.read(), int(stem[2:]))


def lowest(move, do):
    return [s for s in move['steps'] if s['do'] == do and s.get('variant', 0) in (0, 110)]


def test_the_beams_three_commands_are_named_from_made_up_records():
    name = struct.unpack('<11I', b'Waist'.ljust(44, b'\0'))
    move = lg.read(timeline(record(12, 22, 1, 0x43, (0, 15, f(50.0), 0, 1, 1, 0)),
                            record(39, 84, 2, 0x3d, (4,) + name + (1, 1, 12)),
                            record(0, 0, 3, 0xa2, (4, 0, 0, f(250), f(0), f(-500), 100) + (0,) * 9)), 610)
    length, joint, place = (next(s for s in move['steps'] if s['do'] == do) for do in ('particle_length', 'particle_to_joint', 'trainer_place'))
    assert (length['who'], length['node'], length['base'], length['handle']) == (0, 15, 50.0, 1)
    assert (joint['trainer'], joint['joint'], joint['frames'], joint['handle']) == (4, 'Waist', 12, 2)
    assert (place['trainer'], place['who'], place['pos']) == (4, 0, [250.0, 0.0, -500.0])


@there
def test_the_returns_files_hold_their_beam_steps():
    for stem, length, joints in (('ee610', (12, 22), [(11, 11, 0), (39, 84, 12)]), ('ee620', (69, 79), [(68, 68, 0), (98, 150, 12)])):
        move = of(stem)
        assert [(s['at'], s['to'], s['node'], s['base']) for s in lowest(move, 'particle_length')] == [length + (15, 50.0)]
        assert [(s['at'], s['to'], s['frames']) for s in lowest(move, 'particle_to_joint')] == joints
        assert {(s['trainer'], s['joint']) for s in lowest(move, 'particle_to_joint')} == {(4, 'Waist')}
        assert [s['pos'] for s in lowest(move, 'trainer_place')] == [[250.0, 0.0, -500.0]]
        assert not {'0x3d', '0x43', '0xa2'} & {u['code'] for u in move['unread']}


def test_the_records_with_nothing_to_show_are_named():
    from moves import made
    assert {'0xa4', '0xba', '0xcc'} <= made.NOTHING
    assert form.BY_OP[0xb9].command == 'SpecialTameVisible'


@pytest.fixture(scope='module')
def built(tmp_path_factory):
    """The five events made from the game's own files, as the importer's build and `made.make` do it."""
    import import_letsgo_effects as imp
    from moves import made
    out = str(tmp_path_factory.mktemp('events'))
    os.makedirs(os.path.join(out, 'pictures'))
    romfs = os.path.dirname(os.path.dirname(os.path.dirname(WAZA)))
    parts = imp.read_sequence_timelines(romfs, imp.EVENT_SEQUENCES, [])
    particles, seen, saved = {}, {}, {}
    for one in parts.values():
        for p in one['main']['particles']:
            if p['file'] not in particles:
                r, m = imp.read_particle(romfs, p['file'])
                wanted = {(sl['picture'], imp.form_of(sl)) for e in r['emitters'] for sl in e['slots']}
                files = imp.export_pictures(m, r, wanted, os.path.join(out, 'pictures'), seen, saved) if wanted and r['bntx'] else {}
                m.close()
                particles[p['file']] = dict(emitters=[imp.manifest_emitter(e, files) for e in r['emitters']])
    done = made.make(WAZA, out, dict(moves={}, events=parts, particles=particles, models={}), moves=list(parts))
    import json
    held = {}
    for name in done:
        with open(os.path.join(out, 'made', name + '.json'), encoding='utf-8') as h:
            held[name] = json.load(h)
    return out, held


def steps(one, do):
    return [s for s in one['move']['steps'] if s['do'] == do]


@there
def test_the_three_send_outs_are_made_with_their_marks_and_the_burst_alone(built):
    _, held = built
    assert {n: held[n]['marks'] for n in ('ee420', 'ee410', 'ee630')} == {
        'ee420': dict(land=140, appear=151, shown=155, grown=185, ball_gone=158, cry=177),
        'ee410': dict(land=160, appear=170, shown=175, grown=205, ball_gone=178, cry=197),
        'ee630': dict(land=50, appear=60, shown=65, grown=95, ball_gone=67, cry=87)}
    for name in ('ee410', 'ee420', 'ee630'):
        one = held[name]
        assert [e['name'] for e in one['files']['eb004_ballout.ptcl']] == ['tubu_Copy1', 'tubu', 'star1_add', 'ball', 'oura', 'flashA', 'flashA_fast', 'kira_blue', 'ring_Copy1']
        burst, = steps(one, 'particle')
        assert burst['at'] == one['marks']['appear']
        assert [(s['at'], s['to'], s['scale'][0]) for s in steps(one, 'particle_scale')] == [(burst['at'], burst['at'], 2.0), (burst['at'], burst['at'] + 15, 2.5)]
        assert not [s for s in one['move']['steps'] if s['do'].startswith('model') or s['do'] in ('sound', 'cry', 'motion', 'particle_follow_model')]
        assert {s['who'] for s in one['move']['steps'] if 'who' in s} == {0}
    assert not steps(held['ee410'], 'camera_to') and steps(held['ee630'], 'camera_to')


@there
def test_the_return_and_the_faint_are_made_with_the_far_point_and_their_camera(built):
    _, held = built
    want = {'ee610': ([(11, 55), (19, 80), (37, 84)], (21, 35), dict(unseen=36), 88), 'ee620': ([(68, 112), (77, 135), (96, 150)], (80, 88), dict(fall=0, cry=2, unseen=89), 151)}
    for name, (particles, shrink, marks, frames) in want.items():
        one = held[name]
        assert [(s['at'], s['to'], s['file']) for s in lowest(one['move'], 'particle')] == [
            (a, b, f) for (a, b), f in zip(particles, ('ee600_line.ptcl', 'ee600_center.ptcl', 'ee600_absorb.ptcl'))]
        assert [(s['at'], s['to']) for s in steps(one, 'scale') if s['scale'][0] == 0.01] == [shrink]
        assert one['marks'] == marks
        assert one['view']['fps'] == 60 and len(one['view']['position']) == len(one['view']['rotation']) == len(one['view']['fov']) == frames
        points = lowest(one['move'], 'particle_to_point')
    # The game reads `waist` as a number: a true made it drop the whole file (ee610, ee620: the faint's and the recall's light).
        assert points and all(s['point'] == [250.0, 0.0, -500.0] and type(s['waist']) is int and s['waist'] == 1 for s in points)
        assert {f: len(e) for f, e in one['files'].items()} == {'ee600_line.ptcl': 1, 'ee600_center.ptcl': 10, 'ee600_absorb.ptcl': 4}


@there
def test_the_beam_may_touch_its_root_s_edge_and_the_solid_puff_is_drawn_whole(built):
    from PIL import Image
    out, held = built
    for name in ('ee610', 'ee620'):
        beam, = held[name]['files']['ee600_line.ptcl']
        assert 'open_card' not in beam and beam.get('draw') != 'none'
        center = held[name]['files']['ee600_center.ptcl']
        # The solid puff's further picture fades out before its card's edges: it is drawn. (A card whose pictures say their own places
        # keeps them apart, the second clamped over a first that tiles, and the player multiplies the two: the edges are the second's.)
        puff, = [e for e in center if e['name'] == 'smoke_impact']
        assert puff.get('draw') != 'none'
        shaping = puff['picture'].get('second') or puff['picture']
        with Image.open(os.path.join(out, shaping['file'])) as img:
            a = img.convert('RGBA').split()[3]
            assert max(a.crop(side).getextrema()[1] for side in ((0, 0, a.width, 1), (0, a.height - 1, a.width, a.height),
                                                                (0, 0, 1, a.height), (a.width - 1, 0, a.width, a.height))) <= 32
        assert not any(e.get('open_card') for e in center)
    with Image.open(os.path.join(out, beam['picture']['file'])) as img:
        alpha = img.convert('RGBA').split()[3]
        w, h = alpha.size
        sides = {'top': (0, 0, w, 1), 'bottom': (0, h - 1, w, h), 'left': (0, 0, 1, h), 'right': (w - 1, 0, w, h)}
        assert [n for n, side in sides.items() if alpha.crop(side).getextrema()[1] > 32] in ([], ['bottom'])


def test_a_stretched_card_is_open_only_where_it_shows_at_two_borders(tmp_path):
    from PIL import Image
    from moves import made
    for name, sides in (('one', ('b',)), ('two', ('b', 't'))):
        img = Image.new('RGBA', (8, 8), (0, 0, 0, 0))
        for side in sides:
            for x in range(1, 7):
                img.putpixel((x, 7 if side == 'b' else 0), (255, 255, 255, 255))
        img.save(str(tmp_path / (name + '.png')))
    files = {n: [dict(name=n, picture=dict(file=n + '.png', across=1, down=1, frames=1))] for n in ('one', 'two')}
    made.open_cards(files, str(tmp_path), stretched={'one', 'two'})
    assert [files[n][0].get('open_card', False) for n in ('one', 'two')] == [False, True]


@there
def test_an_events_places_keep_their_size_by_body_word(built):
    """The five events' records carry the same size word as the moves' (word 7 of a place, word 11 of a camera): one rule for all."""
    _, held = built
    for name, one in held.items():
        if name != 'ee002':                               # (a level up is no record of the ball)
            assert any(s.get('by_size') for s in one['move']['steps'] if s['do'] == 'particle_place'), name
    assert any(s.get('by_size') for s in held['ee630']['move']['steps'] if s['do'] == 'camera_to')


def test_a_moves_view_runs_from_its_camera_file_to_the_next_reset():
    """TELEPORT (ew100): the camera is given back before it is taken (`camera_reset` and the camera file at frame 0) and again at 180:
    the view runs from the file to that later frame, the clip's last frame held."""
    import struct
    import lg_timeline
    from moves import events

    def record(at, op, text=None):
        body = text.encode().ljust(548, b'\0') if text else struct.pack('<I', 0)
        return struct.pack('<IIII', at, at, 0, op << 16) + body

    def timeline(*records):
        return b'SESD' + struct.pack('<III', 3, 0, 200) + b''.join(records) + struct.pack('<I', 0xFFFFFFFF)

    name = lg_timeline.CAMERA_DIR + 'made_cam/made_cam.gfbcam'
    clip = {'position': [[float(i), 1.0, 0.0] for i in range(161)], 'rotation': [[0.0, 0.0, 0.0, 1.0]] * 161, 'fov': 0.5}
    track = events.view('ew100', timeline(record(0, 0x26), record(0, 0x2c, name), record(180, 0x26)), 'waza', lambda folder, leaf: clip)
    assert len(track['position']) == 181
    assert track['position'][161:] == [clip['position'][-1]] * 20
    # A return's reset stands after its camera file, as ever.
    back = events.view('ee610', timeline(record(0, 0x2c, name), record(87, 0x26)), 'waza', lambda folder, leaf: clip)
    assert len(back['position']) == 88


@there
def test_a_level_up_is_made_with_its_sound(built):
    _, held = built
    assert [s['cue'] for s in steps(held['ee002'], 'sound')] == ['Play_SE_battle_sys_009_lvup']
    assert steps(held['ee002'], 'particle')


@there
def test_hp_coming_back_is_lets_gos_heal_with_its_dome_and_sparkles():
    """es010 holds the sound and the particle file (the dome and the sparkles); ee016 the sound alone."""
    import import_letsgo_effects as imp
    assert imp.HEAL_SEQUENCES == ('es010',)
    moves = imp.read_sequence_timelines(os.path.dirname(os.path.dirname(os.path.dirname(WAZA))), imp.HEAL_SEQUENCES, [])
    told = str(moves['es010'])
    assert 'Play_SE_battle_sys_036_hp_recover' in told and 'es010_heal.ptcl' in told
