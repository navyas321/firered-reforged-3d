import json
import os
import math
import struct
import sys
import pytest

import import_letsgo_trade as trade


def test_a_near_plane_that_moves_is_read_as_one_value_a_frame():
    # ev0330_masaki (BILL's cottage): near and fov move inside a shot.
    assert trade.in_metres(10.0) == 0.1
    assert trade.in_metres([10.0, 20.0]) == [0.1, 0.2]


def test_a_particle_tracks_place_and_size_are_read_in_metres():
    # ev0330_masaki: 0xd is where a track's effect stands (centimetres), 0xf how large it is.
    def record(start, end, track, op, *values):
        return struct.pack('<4I', start, end, track, op << 16) + struct.pack('<4f', *values)

    data = struct.pack('<4I', 0, 0, 0, 1353) + record(136, 136, 41, 0xd, 497.81, 0, 216.03, 0) + record(714, 714, 47, 0xf, 3, 3, 3, 0)
    assert trade.places(data) == {41: [(136, 'at', [4.9781, 0.0, 2.1603])], 47: [(714, 'scale', [3.0, 3.0, 3.0])]}


def test_a_scenes_effects_clips_and_cues_come_with_their_frames_and_places():
    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    data = (struct.pack('<4I', 0, 0, 0, 1353)
            + head(136, 599, 41, 0x1d) + text('data:/bin/demo/res/effect/x/particle/ev0330_Machine_L.ptcl')
            + head(136, 136, 41, 0xd) + struct.pack('<4f', 497.81, 0, 216.03, 0)
            + head(834, 834, 5, 7) + text('data:/bin/demo/res/x/ev0330_pm0033.gfbanmcfg')
            + head(162, 162, 30, 2) + text('Play_EV_cue03'))
    assert trade.scene(data) == {
        'effects': [{'name': 'ev0330_Machine_L.ptcl', 'start': 136, 'end': 599, 'at': [4.9781, 0.0, 2.1603], 'scale': [1.0, 1.0, 1.0], 'ahead': 0}],
        'clips': [{'name': 'ev0330_pm0033.gfbanmcfg', 'start': 834, 'track': 5}],
        'cues': [(162, 'Play_EV_cue03')]}


def test_an_effect_has_already_run_the_frames_its_record_says():
    """The fade's smoke is old when the sequence starts it: the record holds how old, 260 bytes on from its head. The slide's is started new."""
    def record(start, end, track, ahead, path):
        body = (path.encode() + bytes(260))[:260] + struct.pack('<HH', ahead, 0) + bytes(4)
        return struct.pack('<4I', start, end, track, 0x1d << 16) + body

    data = (struct.pack('<4I', 0, 0, 0, 1353)
            + record(834, 1054, 48, 280, 'data:/bin/demo/res/effect/x/particle/ev0330_SlideSmoke.ptcl\0')
            + record(1054, 1353, 49, 300, 'data:/bin/demo/res/effect/x/particle/ev0330_FadeSmoke.ptcl\0')
            + record(714, 834, 47, 0, 'data:/bin/demo/res/effect/x/particle/ev0330_ImpactSmoke.ptcl\0'))
    assert [(e['name'], e['ahead']) for e in trade.scene(data)['effects']] == [
        ('ev0330_SlideSmoke.ptcl', 0), ('ev0330_FadeSmoke.ptcl', 300), ('ev0330_ImpactSmoke.ptcl', 0)]


def test_the_cell_separators_file_holds_its_one_camera_and_its_scene():
    seq = struct.pack('<4I', 0, 0, 0, 1353)
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0, fps=60, frames=1)
    got = trade.cell_manifest(seq, lens)
    assert got == {'frames': 1353, 'camera': {'position': [[1, 2, 3]], 'rotation': [[0, 0, 0, 1]], 'fov': 0.5, 'near': 0.1, 'far': 100.0},
                   'effects': [], 'clips': [], 'cues': []}


def test_the_maker_writes_the_cell_separators_file_from_a_made_up_sequence(tmp_path):
    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    seq = (struct.pack('<4I', 0, 0, 0, 1353)
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_p.gfbcama')
           + head(0, 135, 40, 0x1d) + text('data:/bin/demo/res/effect/ev/particle/light.ptcl')
           + head(0, 1353, 10, 1) + text('data:/bin/demo/res/ev/room/model/bg.gfbmdl')
           + head(0, 0, 10, 7) + text('data:/bin/demo/res/ev/room/anime/bg01.gfbanmcfg'))
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)
    (demo / 'res' / 'effect' / 'ev' / 'particle').mkdir(parents=True)
    (demo / 'res' / 'effect' / 'ev' / 'particle' / 'light.ptcl').write_bytes(b'x')
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0)
    seen = []
    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens, lambda data: [{'name': data.decode()}],
                           lambda data, out: [{'name': 'x', 'slots': [{'file': 'glow', 'across': 4}]}], lambda *a: seen.append(a))
    assert got['files'] == {'light.ptcl': [{'name': 'x', 'picture': {'file': 'pictures/glow.png', 'across': 4, 'down': 1, 'frames': 1}}]}
    assert got['effects'][0]['name'] == 'light.ptcl' and got['models'] == ['bg01'] and [(a[1], a[3]) for a in seen] == [('bg', 'room')]
    assert seen[0][4] == str(demo / 'res' / 'ev' / 'room' / 'anime' / 'bg01.gfbanm')     # the room moves by its own motion
    assert json.loads((tmp_path / 'out' / 'cell.json').read_text()) == json.loads(json.dumps(got))


def test_the_cell_separator_is_made_beside_the_trade_where_the_game_has_it(tmp_path, monkeypatch):
    made = []
    monkeypatch.setattr(trade, 'build_cell', lambda romfs, out: made.append(out))
    assert trade.build_if_present(str(tmp_path), str(tmp_path / 'fx' / 'trade')) is None and made == []
    (tmp_path / 'bin' / 'demo' / 'sequence').mkdir(parents=True)
    (tmp_path / 'bin' / 'demo' / 'sequence' / 'ev0330_masaki.bseq').write_bytes(b'')
    assert trade.build_if_present(str(tmp_path), str(tmp_path / 'fx' / 'trade')) is None
    assert made == [str(tmp_path / 'fx' / 'cell')]


def test_the_scenes_people_and_pokemon_are_made_from_their_own_packs_and_the_scenes_motions(tmp_path):
    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    seq = (struct.pack('<4I', 0, 0, 0, 1353)
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_p.gfbcama')
           + b''.join(head(0, 0, 23, 7) + text('data:/bin/demo/res/ev/%s/anime/ev0330_%s.gfbanmcfg' % (a, a)) for a in ('tr0001', 'bd0001'))
           + head(834, 1353, 5, 7) + text('data:/bin/demo/res/ev/pm0033/anime/ev0330_pm0033.gfbanmcfg'))
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0)
    seen = []
    read = []
    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens, convert_actor=lambda *a: seen.append(a),
                           read_path=lambda motion, pack: read.append((motion, pack)) or [[1.0, 0.0, 2.0, 0.0, 1]])
    archive = tmp_path / 'romfs' / 'bin' / 'archive'
    assert got['models'] == ['ev0330_tr0001', 'ev0330_bd0001', 'ev0330_pm0033']     # PIKACHU too: drawn when it follows RED
    assert [(a[0], a[1], a[2]) for a in seen] == [
        (str(archive / 'chara' / 'data' / 'tr' / 'tr0022_00_red.gfpak'), str(demo / 'res' / 'ev' / 'tr0001' / 'anime' / 'ev0330_tr0001_motion01_p.gfbanm'),
         str(tmp_path / 'out' / 'models' / 'ev0330_tr0001.glb')),
        (str(archive / 'chara' / 'data' / 'bd' / 'bd0001_00_pikachu.gfpak'), str(demo / 'res' / 'ev' / 'bd0001' / 'anime' / 'ev0330_bd0001_motion01.gfbanm'),
         str(tmp_path / 'out' / 'models' / 'ev0330_bd0001.glb')),
        # FireRed's CLEFAIRY stands where Let's Go moves NIDORINO, with its own motions
        (str(archive / 'pokemon' / 'pm0035_00.gfpak'), None, str(tmp_path / 'out' / 'models' / 'ev0330_pm0033.glb'))]
    assert read == [(str(demo / 'res' / 'ev' / 'pm0033' / 'anime' / 'ev0330_pm0033_motion01.gfbanm'), str(archive / 'pokemon' / 'pm0033_00.gfpak'))]
    assert got['paths'] == {'ev0330_pm0033.gfbanmcfg': [[1.0, 0.0, 2.0, 0.0, 1]]}


def test_eevee_has_lets_gos_own_version_of_the_scene_camera_player_and_partner(tmp_path):
    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    seq = (struct.pack('<4I', 0, 0, 0, 1353)
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_p.gfbcama')
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_e.gfbcama')
           + b''.join(head(0, 0, 23, 7) + text('data:/bin/demo/res/ev/%s/anime/ev0330_%s.gfbanmcfg' % (a, a)) for a in ('tr0001', 'bd0002')))
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)

    def lens(folder, stem):
        return dict(position=[[2 if stem == 'cam_e' else 1, 0, 0]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0, fps=60, frames=1)

    seen = []
    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lens, convert_actor=lambda *a: seen.append(a))
    assert (got['camera']['position'], got['camera_eevee']['position']) == ([[1, 0, 0]], [[2, 0, 0]])
    assert got['models'] == ['ev0330_tr0001', 'ev0330_tr0001_e', 'ev0330_bd0002']
    archive = tmp_path / 'romfs' / 'bin' / 'archive'
    made = [(os.path.basename(a[1]), os.path.basename(a[2])) for a in seen]
    assert made == [('ev0330_tr0001_motion01_p.gfbanm', 'ev0330_tr0001.glb'), ('ev0330_tr0001_motion01_e.gfbanm', 'ev0330_tr0001_e.glb'),
                    ('ev0330_bd0002_motion01.gfbanm', 'ev0330_bd0002.glb')]
    assert seen[2][0] == str(archive / 'chara' / 'data' / 'bd' / 'bd0002_00_eievui.gfpak')


def test_the_scenes_cues_come_with_lets_gos_own_waves_made_from_its_banks(tmp_path):
    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    seq = (struct.pack('<4I', 0, 0, 0, 1353)
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_p.gfbcama')
           + head(85, 85, 70, 0x13) + text('Play_keys') + head(98, 98, 70, 0x13) + text('Play_nothing'))
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0)

    class Banks:
        def waves(self, event):
            return [7] if event == 'Play_keys' else None

        def wave(self, wid):
            return b'wem'

    def decode(data, path):
        with open(path, 'wb') as f:
            f.write(data)
        return True

    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens, sounds=(Banks(), decode))
    assert [c[1] for c in got['cues']] == ['Play_keys', 'Play_nothing']
    assert got['waves'] == {'Play_keys': ['made/sounds/lg-7.wav']} and (tmp_path / 'out' / 'made' / 'sounds' / 'lg-7.wav').is_file()


def test_an_emitter_wears_a_picture_that_lies_in_another_effects_file(tmp_path, monkeypatch):
    import lg_particle
    from moves import made
    monkeypatch.setattr(lg_particle, 'read', lambda data: {'emitters': [{'name': 'light', 'slots': []}], 'pictures': {}, 'bntx': None})
    asked = []
    monkeypatch.setattr(made, 'give_borrowed', lambda waza, data, out, infos, folder=None: asked.append(folder) or
                        {(0, 'light'): {'file': 'pictures/glow.png', 'across': 2, 'down': 1, 'frames': 2}})
    slots = trade.slots_of(b'', str(tmp_path / 'out' / 'pictures'), 'shared')
    assert slots[0]['slots'][0]['slot'] == 0
    assert asked == ['shared'] and trade.with_pictures([{'name': 'light'}], slots)[0]['picture'] == {'file': 'pictures/glow.png', 'across': 2, 'down': 1, 'frames': 2}


def test_a_scenes_emitter_keeps_how_it_thins_by_the_scene(tmp_path, monkeypatch):
    """The scene's import took each emitter's name and pictures alone, so every smoke card was drawn hard."""
    import lg_particle
    from moves import made
    monkeypatch.setattr(lg_particle, 'read', lambda data: {'emitters': [{'name': 'smoke', 'slots': [], 'soft': 1.5, 'near_fade': [0.2, 0.5]},
                                                                        {'name': 'light', 'slots': []}], 'pictures': {}, 'bntx': None})
    slots = trade.slots_of(b'', str(tmp_path / 'out' / 'pictures'))
    got = trade.worn('s.ptcl', [{'name': 'smoke'}, {'name': 'light'}], slots, {}, str(tmp_path / 'out'))
    assert (got[0]['soft'], got[0]['near_fade']) == (1.5, [0.2, 0.5])
    assert 'soft' not in got[1] and 'near_fade' not in got[1]


def test_the_path_one_pokemon_is_moved_on_is_read_frame_by_frame_for_another_to_walk():
    # standing 1 m up, coming down while it walks along -z (turned about), then still; the last key sends it off: not walked
    keys = [(0, [100.0, 46.0, 200.0]), (1, [100.0, 10.0, 190.0]), (2, [100.0, 10.0, 190.0]), (3, [0.0, 10.0, 0.0])]
    turn = [(0, [0.0, 0.0, 0.0, 1.0])]
    motion = dict(frames=4, fps=60, bones={'Waist': dict(trans=keys, rot=turn)})
    got = trade.path_of(motion, 10.0, (0.0, 0.0, 0.0, 1.0))
    assert [[round(abs(v), 3) for v in f] for f in got] == [[1.0, 0.36, 2.0, round(math.pi, 3), 0], [1.0, 0.0, 1.9, round(math.pi, 3), 1], [1.0, 0.0, 1.9, round(math.pi, 3), 0]]


def test_one_of_the_scenes_waves_is_decoded_by_the_moves_own_decoder(tmp_path):
    from moves import wwise
    program = tmp_path / 'vgm.py'     # run as the moves run vgmstream: `<program> -o <wav> <wem>`
    program.write_text("import sys\nwav, wem = sys.argv[2], sys.argv[3]\nopen(wav, 'wb').write(b'RIFF' + open(wem, 'rb').read())\n")

    class Banks:
        def waves(self, event):
            return [7]

        def wave(self, wid):
            return b'one wave'

    got = trade.cell_waves('', str(tmp_path / 'out'), [[85, 'Play_keys']], (Banks(), wwise.decoder([sys.executable, str(program)])))
    assert got == {'Play_keys': ['made/sounds/lg-7.wav']}
    assert (tmp_path / 'out' / 'made' / 'sounds' / 'lg-7.wav').read_bytes() == b'RIFFone wave'


def added_under_demo_model(monkeypatch, *names):
    """A stage whose added parts are `names` (each hung on `demo_model`), with no picture of its own."""
    bones = [dict(name='demo_model', parent=-1)] + [dict(name=n, parent=0) for n in names]
    model = dict(bones=bones, groups=[dict(bone=i + 1) for i in range(len(names))], materials=[], textures=[])
    monkeypatch.setattr(trade, 'stage_model', lambda path: model)


def test_the_cottages_own_room_is_not_written_over_the_made_one_and_a_one_channel_card_is_drawn_as_the_file_says(tmp_path, monkeypatch):
    added_under_demo_model(monkeypatch)
    from PIL import Image

    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    seq = (struct.pack('<4I', 0, 0, 0, 1353)
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_p.gfbcama')
           + head(0, 135, 40, 0x1d) + text('data:/bin/demo/res/effect/ev/particle/smoke.ptcl')
           + head(0, 1353, 10, 1) + text('data:/bin/demo/res/ev/r025r0101/model/ev0330_BG.gfbmdl'))
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)
    (demo / 'res' / 'effect' / 'ev' / 'particle').mkdir(parents=True)
    (demo / 'res' / 'effect' / 'ev' / 'particle' / 'smoke.ptcl').write_bytes(b'x')
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0)

    def slots(data, out):
        os.makedirs(out, exist_ok=True)
        card = Image.new('L', (4, 4), 0)
        card.putpixel((1, 1), 200)
        card.save(os.path.join(out, 'puff.png'))
        return [{'name': 'x', 'slots': [{'file': 'puff', 'slot': 0}]}]

    def room(root, name, out, *a):     # the made room's own floor again: nothing of it may be drawn
        doc = json.dumps({'nodes': [{'name': 'mesh_floor_00', 'mesh': 0}]}).encode()
        doc += b' ' * (-len(doc) % 4)
        with open(out, 'wb') as f:
            f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(doc)) + struct.pack('<I4s', len(doc), b'JSON') + doc)

    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens, lambda data: [{'name': 'x'}], slots,
                           room, read_infos=lambda data: {'puff': {'map': (2, 2, 2, 2), 'fmt': 0x1d01}})
    data = (tmp_path / 'out' / 'models' / 'ev0330_BG.glb').read_bytes()
    assert got['models'] == ['ev0330_BG'] and json.loads(data[20:])['nodes'] == [{'name': 'mesh_floor_00'}]
    picture = got['files']['smoke.ptcl'][0]['picture']['file']
    drawn = Image.open(tmp_path / 'out' / picture).convert('RGBA')
    assert drawn.getpixel((0, 0))[3] == 0 and drawn.getpixel((1, 1))[3] == 200


def test_the_cells_room_is_made_with_the_walls_and_things_the_scene_adds_and_nothing_else(tmp_path, monkeypatch):
    added_under_demo_model(monkeypatch, 'demo_wall_09')
    def head(start, end, track, op):
        return struct.pack('<4I', start, end, track, op << 16)

    def text(value):
        return value.encode() + b'\0' * (4 - len(value) % 4)

    def glb(path, *a):
        doc = json.dumps({'asset': {'version': '2.0'}, 'meshes': [{}, {}],
                          'nodes': [{'name': 'mesh_floor_00', 'mesh': 0, 'skin': 0}, {'name': 'mesh_demo_wall_09', 'mesh': 1}]}).encode()
        doc += b' ' * (-len(doc) % 4)
        with open(path if str(path).endswith('.glb') else a[1], 'wb') as f:
            f.write(struct.pack('<4sII', b'glTF', 2, 20 + len(doc) + 12) + struct.pack('<I4s', len(doc), b'JSON') + doc + struct.pack('<I4s', 4, b'BIN\0') + b'body')

    seq = (struct.pack('<4I', 0, 0, 0, 1353)
           + head(0, 0, 0, 0x35) + text('data:/bin/demo/res/ev/camera/cam_p.gfbcama')
           + head(0, 1353, 10, 1) + text('data:/bin/demo/res/ev/r025r0101/model/ev_BG.gfbmdl')
           + head(0, 0, 10, 7) + text('data:/bin/demo/res/ev/r025r0101/anime/ev0330_BG01.gfbanmcfg'))
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0)
    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens,
                           convert_model=lambda root, name, out, *a: glb(out))
    assert got['models'] == ['ev0330_BG01']
    data = (tmp_path / 'out' / 'models' / 'ev0330_BG01.glb').read_bytes()
    size = struct.unpack_from('<I', data, 12)[0]
    nodes = json.loads(data[20:20 + size])['nodes']
    assert nodes == [{'name': 'mesh_floor_00'}, {'name': 'mesh_demo_wall_09', 'mesh': 1}]
    assert struct.unpack_from('<I', data, 8)[0] == len(data) and data.endswith(b'body')


def test_a_picture_of_two_offsets_is_the_shimmer_of_the_air_and_no_colour_to_show(tmp_path):
    """BILL's flash: the blur's picture holds where the screen behind is bent from (red and green, no blue, no see-through); drawn as a
    colour it laid a yellow sheet over the whole picture (the owner's reel, 12-24). A mask and a smoke are drawn as before."""
    from PIL import Image
    for name, pixels in (('bend', [(255, 0, 0, 255), (0, 255, 0, 255)]), ('mask', [(255, 255, 255, 255), (0, 0, 0, 0)])):
        img = Image.new('RGBA', (2, 1))
        img.putdata(pixels)
        img.save(tmp_path / (name + '.png'))
    emitters = [{'alpha': [[0, 0.7]], 'picture': {'file': 'bend.png'}}, {'alpha': [[0, 0.7]], 'picture': {'file': 'mask.png'}}, {'alpha': [[0, 1]]}]
    assert [e['alpha'] for e in trade.unseen_offsets(emitters, str(tmp_path))] == [[[0.0, 0.0]], [[0, 0.7]], [[0, 1]]]
    # One the maker reads as bending what is behind it is drawn by the bend (the air's bend of BILL's scene): its strength stays.
    bent = [{'alpha': [[0, 0.7]], 'picture': {'file': 'bend.png'}, 'bend': [0.1, 0.1]}]
    assert trade.unseen_offsets(bent, str(tmp_path))[0]['alpha'] == [[0, 0.7]]


def test_a_part_of_the_scene_stands_at_its_own_place_and_a_part_that_moves_keeps_its_way():
    """The slide's smoke says 7 metres along from the file's point, the machine's window 1.6 metres up: read from no place they lay
    at the room's corner and on the floor. A moving part's keys say where it is already."""
    way = {True: [{'path': [[0, 7.0, 0.0, 0.0]]}, {'path': [[9, 14.0, 0.0, 0.0]]}, {}], False: [{}, {'path': [[9, 7.0, 0.0, 0.0]]}, {}]}
    got = trade.placed_emitters(b'', lambda data, world=False: [dict(e) for e in way[world]])
    assert got == [{'path': [[0, 7.0, 0.0, 0.0]]}, {'path': [[9, 7.0, 0.0, 0.0]]}, {}]


def test_a_part_of_the_scene_that_is_not_marked_to_fire_once_goes_on():
    """The machine's windows were lit for 20 frames and then dark; Let's Go's stay lit all shot long. A mesh that fires once, which
    the placed world's reading keeps going on its own (its count of frames becomes its life), is left to fire once here."""
    plain = [{'name': 'window_2', 'every': 20, 'duration': 1}, {'name': 'tips', 'every': 4, 'duration': 1}, {'name': 'obj_light_L', 'every': 100, 'duration': 1}]
    world = [{'name': 'window_2', 'every': 20, 'duration': 20, 'loop': True}, {'name': 'tips', 'every': 4, 'duration': 1},
             {'name': 'obj_light_L', 'every': 200, 'duration': 200, 'loop': True}]
    got = trade.placed_emitters(b'', lambda data, world_=False, **k: [dict(e) for e in (world if k.get('world', world_) else plain)])
    assert got == [{'name': 'window_2', 'every': 20, 'duration': 20, 'loop': True}, plain[1], plain[2]]


def test_the_computers_light_adds_to_what_is_there_and_covers_nothing():
    """Let's Go's frame at BILL's computer shows the wall's seams through the screen's light; drawn over, it was a cyan disc 4 m across."""
    emitters = [{'name': 'light', 'blend': 'over', 'alpha': [[0.0, 1.0]]}, {'name': 'light', 'blend': 'add', 'alpha': [[0.0, 0.35]]},
                {'name': 'smoke_C', 'blend': 'over', 'alpha': [[0.0, 1.0]]}]
    got = trade.screen_lights(emitters)
    assert [(e['blend'], e['alpha']) for e in got] == [('add', [[0.0, 0.22]]), ('add', [[0.0, 0.35]]), ('over', [[0.0, 1.0]])]


def made_glb(path, nodes, keys=None, meshes=None, materials=None):
    """A made-up .glb: `nodes`; `keys` {node: [(seconds, [x, y, z])]} its motion; `meshes` [(material, [corner of each triangle])]."""
    doc, body = {'asset': {'version': '2.0'}, 'nodes': nodes, 'accessors': [], 'bufferViews': [], 'buffers': [{'byteLength': 0}]}, bytearray()

    def add(rows, kind, form, code):
        data = struct.pack('<%d%s' % (len(rows) * len(rows[0]), form), *[v for r in rows for v in r])
        doc['bufferViews'].append({'buffer': 0, 'byteOffset': len(body), 'byteLength': len(data)})
        a = {'bufferView': len(doc['bufferViews']) - 1, 'componentType': code, 'count': len(rows), 'type': kind}
        if kind == 'VEC3':
            a['min'], a['max'] = [min(c) for c in zip(*rows)], [max(c) for c in zip(*rows)]
        doc['accessors'].append(a)
        body.extend(data)
        return len(doc['accessors']) - 1

    if materials:
        doc['materials'] = [{'name': m} for m in materials]
        doc['meshes'] = [{'primitives': [{'attributes': {'POSITION': add(corners, 'VEC3', 'f', 5126)},
                                          'indices': add([[i] for i in range(len(corners))], 'SCALAR', 'I', 5125), 'material': i}]}
                         for i, (_material, corners) in enumerate(meshes)]
    if keys:
        doc['animations'] = [{'samplers': [], 'channels': []}]
        for node, frames in keys.items():
            motion = doc['animations'][0]
            motion['samplers'].append({'input': add([[t] for t, _v in frames], 'SCALAR', 'f', 5126), 'output': add([v for _t, v in frames], 'VEC3', 'f', 5126)})
            motion['channels'].append({'sampler': len(motion['samplers']) - 1, 'target': {'node': node, 'path': 'translation'}})
    doc['buffers'][0]['byteLength'] = len(body)
    text = json.dumps(doc).encode()
    text += b' ' * (-len(text) % 4)
    body += b'\0' * (-len(body) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 28 + len(text) + len(body)) + struct.pack('<I4s', len(text), b'JSON') + text + struct.pack('<I4s', len(body), b'BIN\0') + body)


def read_glb(path):
    data = open(path, 'rb').read()
    size = struct.unpack_from('<I', data, 12)[0]
    return json.loads(data[20:20 + size]), data[28 + size:]


def made_scene(tmp_path, commands):
    """A made-up cell separator of `commands` [(start, end, track, op, text)] and the camera's."""
    seq = struct.pack('<4I', 0, 0, 0, 1353)
    for start, end, track, op, value in [(0, 0, 0, 0x35, 'data:/bin/demo/res/ev/camera/cam_p.gfbcama')] + commands:
        seq += struct.pack('<4I', start, end, track, op << 16) + value.encode() + b'\0' * (4 - len(value) % 4)
    demo = tmp_path / 'romfs' / 'bin' / 'demo'
    (demo / 'sequence').mkdir(parents=True)
    (demo / 'sequence' / 'ev0330_masaki.bseq').write_bytes(seq)
    return demo


def forward(q, way=(0.0, 0.0, -1.0)):
    x, y, z, w = q
    t = [2 * (y * way[2] - z * way[1]), 2 * (z * way[0] - x * way[2]), 2 * (x * way[1] - y * way[0])]
    return [way[0] + w * t[0] + y * t[2] - z * t[1], way[1] + w * t[1] + z * t[0] - x * t[2], way[2] + w * t[2] + x * t[1] - y * t[0]]


def test_the_face_shot_is_turned_onto_reds_head_from_the_cameras_own_place(tmp_path):
    """Let's Go's camera for BILL's face shot looks past RED's stand-in: at frame 650 the cosine to RED's head was 0.94."""
    made_scene(tmp_path, [(0, 0, 23, 7, 'data:/bin/demo/res/ev/tr0001/anime/ev0330_tr0001.gfbanmcfg')])
    head = lambda t: [-127.0 + 2 * t, 97.0, 347.0]      # cm, under the model's scale of a hundredth
    lens = dict(position=[[7.36, 0.02, 3.0]] * 1354, rotation=[[0.0, 0.990, 0.0, 0.0]] * 1354, fov=0.5, near=0.1, far=100.0)

    def red(pack, motion, out):
        made_glb(out, [{'name': 'letsgo_char', 'scale': [0.01] * 3, 'translation': [7.36, 0.0, 3.0], 'children': [1]}, {'name': 'Head'}],
                 keys={1: [(0.0, head(0.0)), (20.0, head(20.0)), (20.0, head(20.0))]})

    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens, convert_actor=red)
    camera = got['camera']
    for frame in (600, 650, 713):
        there = [7.36 + head(frame / 60)[0] / 100, 0.97, 3.0 + 3.47]
        way = [a - b for a, b in zip(there, camera['position'][frame])]
        cosine = sum(a * b for a, b in zip(forward(camera['rotation'][frame]), way)) / math.hypot(*way)
        assert cosine >= 0.999, (frame, cosine)
        assert abs(forward(camera['rotation'][frame], (1.0, 0.0, 0.0))[1]) < 1e-4, 'no roll'
    assert camera['rotation'][599] == camera['rotation'][714] == [0.0, 0.990, 0.0, 0.0]
    assert camera['position'] == lens['position'] and camera['fov'] == 0.5
    assert json.load(open(tmp_path / 'out' / 'cell.json'))['camera']['rotation'] == camera['rotation']


def test_the_rooms_walls_are_added_from_the_made_walls_top_up(tmp_path, monkeypatch):
    added_under_demo_model(monkeypatch, 'demo_wall_09', 'demo_wall_08', 'demo_box')
    """The made room's walls end at 3.2 m and Let's Go's at 5.2 m: black stood above them in the scene."""
    made_scene(tmp_path, [(0, 1353, 10, 1, 'data:/bin/demo/res/ev/r025r0101/model/ev_BG.gfbmdl'),
                          (0, 0, 10, 7, 'data:/bin/demo/res/ev/r025r0101/anime/ev0330_BG01.gfbanmcfg')])
    lens = dict(position=[[1, 2, 3]], rotation=[[0, 0, 0, 1]], fov=0.5, near=0.1, far=100.0)

    def quad(low, high):
        a, b, c, d = [0.0, low, 0.0], [400.0, low, 0.0], [400.0, high, 0.0], [0.0, high, 0.0]
        return [a, b, c, a, c, d]

    meshes = [('paper01', quad(0, 560)), ('wall01_r025r01', quad(16, 521)), ('flame_r025r01', quad(0, 560)), ('flame_r025r01', quad(521, 560)),
              ('wall01_r025r01', quad(16, 521)), ('flame_r025r01', quad(0, 16)), ('box01', quad(0, 42))]
    names = ['mesh_floor_00', 'mesh_wall', 'mesh_frame', 'mesh_top', 'mesh_demo_wall_09', 'mesh_demo_wall_08', 'mesh_demo_box']

    def room(root, name, out, *a):
        made_glb(out, [{'name': n, 'mesh': i} for i, n in enumerate(names)], meshes=meshes, materials=[m for m, _c in meshes])

    got = trade.build_cell(str(tmp_path / 'romfs'), str(tmp_path / 'out'), lambda folder, stem: lens, convert_model=room)
    assert got['models'] == ['ev0330_BG01']
    doc, body = read_glb(tmp_path / 'out' / 'models' / 'ev0330_BG01.glb')
    drawn = {n['name']: doc['meshes'][n['mesh']]['primitives'][0] for n in doc['nodes'] if 'mesh' in n}
    assert sorted(drawn) == ['mesh_demo_box', 'mesh_demo_wall_08', 'mesh_demo_wall_09', 'mesh_frame', 'mesh_wall']
    for name, top in (('mesh_wall', 521.0), ('mesh_frame', 560.0)):
        a = doc['accessors'][drawn[name]['attributes']['POSITION']]
        assert (a['min'][1], a['max'][1]) == (320.0, top)
        view = doc['bufferViews'][a['bufferView']]
        heights = struct.unpack_from('<%df' % (3 * a['count']), body, view['byteOffset'])[1::3]
        assert min(heights) == 320.0 and doc['accessors'][drawn[name]['indices']]['count'] >= 6
    assert doc['buffers'][0]['byteLength'] <= len(body)


def test_every_light_card_of_the_scene_adds_a_small_share_whatever_its_name():
    """Let's Go's soft light picture laid over at 0.8 was a yellow sheet across the picture; on five more it was added whole."""
    def card(name, picture, blend, alpha):
        return {'name': name, 'blend': blend, 'alpha': [[0.0, alpha]], 'picture': {'file': 'made/pictures/%s.png' % picture}}

    got = trade.screen_lights([card('light_L', 'fxpt_0_blurmask601_u-w', 'over', 0.8), card('G_light', 'fxpt_0_blurmask601_u', 'add', 1.0),
                               card('back_gen', 'fxpt_0_blurmask601_u', 'subtract', 0.4), card('wind', 'fxpt_2_wind001_m-r', 'over', 1.0)])
    assert [(e['blend'], e['alpha'][0][1]) for e in got] == [('add', 0.176), ('add', 0.22), ('subtract', 0.4), ('over', 1.0)]


def clip_file(eye, point, up=None):
    """A made-up .gfbcama: `eye` and `point` one a frame (cm), the lens fixed, the start turn given by the test (`_rot_track`)."""
    from test_material_anim import build
    fixed = lambda v: ('tab', {0: ('f', v)})
    lens = {0: ('B', 1), 1: fixed(1.0), 2: ('B', 1), 3: fixed(900.0), 4: ('B', 1), 5: fixed(0.5)}
    move = {0: ('B', 1), 1: ('tab', {}), 2: ('B', 2), 3: ('tab', {0: ('vec3', eye)}), 6: ('B', 2), 7: ('tab', {0: ('vec3', point)})}
    if up:
        move.update({4: ('B', 1), 5: ('tab', {0: ('fff', up)})})
    return build({0: ('tab', {1: ('I', len(eye)), 2: ('I', 60)}), 1: ('tab', {1: ('tab', lens), 2: ('tab', move)})})


def turned(q, v):
    x, y, z, w = q
    t = (2 * (y * v[2] - z * v[1]), 2 * (z * v[0] - x * v[2]), 2 * (x * v[1] - y * v[0]))
    return (v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0])


def test_a_camera_looks_at_its_point_at_every_frame(monkeypatch):
    """Let's Go's file holds the point the camera looks at; its one rotation is only the start's. Left out, the camera slid past what it films."""
    import gfbanm
    monkeypatch.setattr(gfbanm, '_rot_track', lambda kind, tt: [(0, (0.0, 0.0, 0.0, 1.0))])
    eye = [(0.0, 100.0, 400.0), (400.0, 100.0, 0.0), (0.0, 100.0, -400.0), (-400.0, 100.0, 0.0)]
    got = trade.camera_of(clip_file(eye, [(0.0, 100.0, 0.0)] * 4), 'round')
    for i, look in enumerate(((0, 0, -1), (-1, 0, 0), (0, 0, 1), (1, 0, 0))):
        assert turned(got['rotation'][i], (0, 0, -1)) == pytest.approx(look, abs=1e-4), i
        assert turned(got['rotation'][i], (0, 1, 0)) == pytest.approx((0, 1, 0), abs=1e-4), i


def test_a_cameras_own_up_leans_it_and_a_start_turn_that_does_not_look_at_the_point_is_kept(monkeypatch):
    import gfbanm
    monkeypatch.setattr(gfbanm, '_rot_track', lambda kind, tt: [(0, (0.0, 0.0, 0.0, 1.0))])
    eye, point = [(0.0, 0.0, 400.0)] * 2, [(0.0, 0.0, 0.0)] * 2
    lean = trade.camera_of(clip_file(eye, point, up=(0.6, 0.8, 0.0)), 'lean')
    assert turned(lean['rotation'][1], (0, 1, 0)) == pytest.approx((0.6, 0.8, 0.0), abs=1e-4)
    # evolution_camera: it stands still and frames beside its point, 6.8 degrees off: its own turn is the file's framing.
    kept = trade.camera_of(clip_file([(0.0, 145.9, 482.0)] * 2, point), 'beside')
    assert kept['rotation'] == [[0.0, 0.0, 0.0, 1.0]] * 2

def test_a_start_turns_own_lean_stays_while_the_camera_turns(monkeypatch):
    import gfbanm
    lean = math.radians(15.0)   # about the camera's own way: w_p1_112's start is leaned so, and the file's up track is zero there
    monkeypatch.setattr(gfbanm, '_rot_track', lambda kind, tt: [(0, (0.0, 0.0, math.sin(lean / 2), math.cos(lean / 2)))])
    got = trade.camera_of(clip_file([(0.0, 0.0, 400.0), (400.0, 0.0, 0.0)], [(0.0, 0.0, 0.0)] * 2), 'leaned')
    assert turned(got['rotation'][1], (0, 0, -1)) == pytest.approx((-1, 0, 0), abs=1e-4)
    assert turned(got['rotation'][1], (0, 1, 0)) == pytest.approx((0, math.cos(lean), math.sin(lean)), abs=1e-4)

def test_where_the_aim_says_what_the_files_turn_says_the_files_turn_stands(monkeypatch):
    # The shake camera: still, its up (0, 1, 0), and its point gives a turn a few thousandths of a degree from the file's own.
    import gfbanm
    half = math.radians(-5.0) / 2
    start = (math.sin(half), 0.0, 0.0, math.cos(half))
    monkeypatch.setattr(gfbanm, '_rot_track', lambda kind, tt: [(0, start)])
    point = [(0.0, -400.0 * math.tan(math.radians(5.004)), 0.0)] * 2
    got = trade.camera_of(clip_file([(0.0, 0.0, 400.0)] * 2, point, up=(0.0, 1.0, 0.0)), 'shake')
    assert got['rotation'] == [[round(c, 6) for c in start]] * 2
