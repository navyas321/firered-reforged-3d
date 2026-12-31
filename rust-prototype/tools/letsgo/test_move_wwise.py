"""A move's sound events read from a made-up Wwise bank: which wave each plays, and the wave written by a made-up decoder."""
import json
import os
import struct
import sys

from moves import wwise


def chunk(tag, body):
    return tag + struct.pack('<I', len(body)) + body


def obj(kind, oid, body):
    return struct.pack('<BII', kind, len(body) + 4, oid) + body


def bank(*objects, media=()):
    out = chunk(b'BKHD', struct.pack('<II', 135, 1))
    if media:
        index, data = b'', b''
        for wid, blob in media:
            index += struct.pack('<III', wid, len(data), len(blob))
            data += blob
        out += chunk(b'DIDX', index) + chunk(b'DATA', data)
    return out + chunk(b'HIRC', struct.pack('<I', len(objects)) + b''.join(objects))


def event(name, *actions):
    return obj(4, wwise.short_id(name), struct.pack('<B%dI' % len(actions), len(actions), *actions))


def action(oid, target, kind=0x0403):
    return obj(3, oid, struct.pack('<HIB', kind, target, 0))


def sound(oid, wave):
    return obj(2, oid, struct.pack('<IBI', 0x40001, 0, wave) + bytes(8))


def test_an_events_name_is_its_id_whatever_its_case():
    assert wwise.short_id('Play_Made') == wwise.short_id('play_made') != wwise.short_id('play_other')


def test_an_event_plays_the_waves_of_the_sounds_its_play_actions_name():
    table = wwise.Banks([bank(event('one', 10), action(10, 20), sound(20, 7)),
                         bank(event('two', 11, 12), action(11, 20), action(12, 21), sound(21, 8))])
    assert table.waves('one') == [7]
    assert table.waves('two') == [7, 8]      # two play actions: both at once


def test_an_event_that_is_not_one_sound_an_action_is_not_read():
    table = wwise.Banks([bank(event('pick', 10), action(10, 30), obj(6, 30, bytes(12)),
                              event('stop', 11), action(11, 20, kind=0x0102), sound(20, 7))])
    assert table.waves('pick') is None       # a container chooses: which wave is not this reader's to say
    assert table.waves('stop') is None       # nothing is played
    assert table.waves('nobody') is None


def switch(oid, default, groups):
    """A switch container: node words, then the switch's group and default, the children, and each switch's own children."""
    children = [k for items in groups.values() for k in items]
    body = bytes(6) + struct.pack('<IIBI%dII' % len(children), 77, default, 0, len(children), *children, len(groups))
    for value, items in groups.items():
        body += struct.pack('<II%dI' % len(items), value, len(items), *items)
    return obj(6, oid, body + bytes(30))


def test_a_switch_the_game_leaves_alone_plays_its_default():
    """SACRED FIRE's event plays a switch of two: unset, Wwise plays the default's sounds."""
    table = wwise.Banks([bank(event('pick', 10), action(10, 30), switch(30, 2, {1: [20], 2: [21]}), sound(20, 7), sound(21, 8))])
    assert table.waves('pick') == [8]


def test_a_waves_bytes_are_the_loose_files_and_else_the_banks():
    table = wwise.Banks([bank(media=[(7, b'short'), (8, b'inside')])], loose=lambda wid: b'whole' if wid == 7 else None)
    assert (table.wave(7), table.wave(8), table.wave(9)) == (b'whole', b'inside', None)


def test_a_moves_sound_steps_get_their_wave_files(tmp_path):
    table = wwise.Banks([bank(event('one', 10), action(10, 20), sound(20, 7), media=[(7, b'wem seven')])])
    fake = tmp_path / 'decoder.py'
    fake.write_text("import sys\nassert sys.argv[1] == '-o'\nopen(sys.argv[2], 'wb').write(b'RIFF' + open(sys.argv[3], 'rb').read())\n")
    move = {'steps': [{'do': 'sound', 'at': 0, 'cue': 'one'}, {'do': 'sound', 'at': 9, 'cue': 'one'}, {'do': 'sound', 'at': 12, 'cue': 'nobody'},
                      {'do': 'damage', 'at': 12}]}
    wwise.give_waves(move, table, wwise.decoder([sys.executable, str(fake)]), str(tmp_path), 'lg')
    assert [s.get('waves') for s in move['steps']] == [['made/sounds/lg-7.wav'], ['made/sounds/lg-7.wav'], None, None]
    assert (tmp_path / 'made' / 'sounds' / 'lg-7.wav').read_bytes() == b'RIFFwem seven'
    assert os.listdir(tmp_path / 'made' / 'sounds') == ['lg-7.wav']


def test_a_wave_that_does_not_decode_leaves_its_step_without(tmp_path):
    table = wwise.Banks([bank(event('one', 10), action(10, 20), sound(20, 7), media=[(7, b'x')])])
    move = {'steps': [{'do': 'sound', 'at': 0, 'cue': 'one'}]}
    wwise.give_waves(move, table, wwise.decoder([sys.executable, '-c', 'import sys; sys.exit(1)']), str(tmp_path), 'bd')
    assert 'waves' not in move['steps'][0] and not os.listdir(tmp_path / 'made' / 'sounds')


def test_a_made_move_carries_its_own_sounds_where_the_banks_are_given(tmp_path):
    from moves import made
    command = {'Macro': {'Name': 'Sound3DPostEvent', 'Values': [{'Name': 'event', 'Values': ['one']}]}, 'IsActive': True,
               'StartFrame': 4, 'EndFrame': 4, 'group': 1}
    table = wwise.Banks([bank(event('one', 10), action(10, 20), sound(20, 7), media=[(7, b'w')])])
    assert made.make_bd(lambda number: [command], None, str(tmp_path), moves=(5,), sounds=(table, lambda data, out: bool(open(out, 'wb').write(data)))) == [5]
    out = json.load(open(tmp_path / 'made' / '5.json'))
    assert out['move']['steps'] == [{'at': 4, 'to': 4, 'do': 'sound', 'cue': 'one', 'waves': ['made/sounds/bd-7.wav']}]
    assert (tmp_path / 'made' / 'sounds' / 'bd-7.wav').read_bytes() == b'w'


def test_every_move_setup_makes_has_its_own_waves_on_disk_each_at_its_effects_frame(tmp_path):
    # A picture of a move says nothing of its sound, so the made files are held to it: a move whose sound does not come is not
    # made, and every made one names waves that are there after the clean-up, each from the frame its effect file says.
    from moves import made
    heard = lambda cue, frame: {'Macro': {'Name': 'Sound3DPostEvent', 'Values': [{'Name': 'event', 'Values': [cue]}]}, 'IsActive': True,
                                'StartFrame': frame, 'EndFrame': frame, 'group': 1}
    files = {5: [heard('one', 4), heard('two', 37)], 6: [heard('one', 0), heard('nobody', 9)]}
    table = wwise.Banks([bank(event('one', 10), action(10, 20), sound(20, 7), event('two', 11), action(11, 21), sound(21, 8),
                              media=[(7, b'w'), (8, b'x')])])
    done = made.make_bd(files.__getitem__, None, str(tmp_path), moves=(5, 6), gated=True,
                        sounds=(table, lambda data, out: bool(open(out, 'wb').write(data))))
    assert done == [5] and not (tmp_path / 'made' / '6.json').exists()
    made.prune(str(tmp_path), 'bdsp', set(done))
    for number in done:
        steps = json.load(open(tmp_path / 'made' / ('%d.json' % number)))['move']['steps']
        assert [s['at'] for s in steps] == [command['StartFrame'] for command in files[number]]
        assert all(s['waves'] and all((tmp_path / wave).is_file() for wave in s['waves']) for s in steps)


def test_a_folder_of_banks_and_loose_waves_is_read_and_only_where_setup_brings_a_decoder(tmp_path, monkeypatch):
    folder = tmp_path / 'banks' / 'deep'
    folder.mkdir(parents=True)
    (folder / 'a.bnk').write_bytes(bank(event('one', 10), action(10, 20), sound(20, 7), media=[(7, b'start')]))
    (folder / '7.wem').write_bytes(b'whole')
    exe = tmp_path / 'decoder.exe'
    exe.write_bytes(b'')
    monkeypatch.delenv(wwise.DECODER, raising=False)
    assert wwise.of_game(str(tmp_path / 'banks')) is None      # no decoder: the moves keep our sounds
    monkeypatch.setenv(wwise.DECODER, str(exe))
    assert wwise.of_game(str(tmp_path / 'nowhere')) is None
    table, decode = wwise.of_game(str(tmp_path / 'banks'))
    assert (table.waves('one'), table.wave(7)) == ([7], b'whole') and callable(decode)


def test_setup_is_told_in_plain_words_why_moves_keep_our_sounds(tmp_path, monkeypatch, capsys):
    monkeypatch.delenv(wwise.DECODER, raising=False)
    assert wwise.of_game(str(tmp_path), "Let's Go's") is None
    assert capsys.readouterr().out == "moves: no decoder for Let's Go's sounds: those moves play this game's sounds\n"
    exe = tmp_path / 'decoder.exe'
    exe.write_bytes(b'')
    monkeypatch.setenv(wwise.DECODER, str(exe))
    assert wwise.of_game(str(tmp_path / 'empty'), "Brilliant Diamond's") is None
    assert capsys.readouterr().out == "moves: no sound bank of Brilliant Diamond's in these files: those moves play this game's sounds\n"
    assert wwise.of_game(str(tmp_path / 'empty')) is None and capsys.readouterr().out == ''      # asked quietly: nothing said
