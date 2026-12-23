"""Let's Go's sound points: list 21 as a zone's `sounds`, and their waves written beside world/sounds.json (everything made up)."""
import json
import struct

from moves import wwise
from world import made_sounds


def test_a_sound_nobody_can_name_is_not_played():
    rows = [{'at': (550.0, 0.0, -750.0), 'sound': {'event': 0x6c281bff, 'half': (400.0, 100.0, 250.0)}}]
    assert made_sounds.placed(rows, (0, 0)) == []


def test_a_sound_point_is_written_in_the_zone_s_cells():
    # (The box's event is made up: the gym's own stood here, and it is not played.)
    rows = [{'at': (10400.0, 0.0, 1650.0), 'sound': {'event': 0x3fff38d4, 'half': None}},
            {'at': (550.0, 0.0, -750.0), 'sound': {'event': 0x00000abc, 'half': (400.0, 100.0, 250.0)}}, None]
    assert made_sounds.placed(rows, (100, -10)) == [
        {'event': '3fff38d4', 'at': [4.0, 0.0, 26.5]},
        {'event': '00000abc', 'at': [-94.5, 0.0, 2.5], 'half': [4.0, 1.0, 2.5]}]


def thing(kind, oid, body):
    return struct.pack('<BII', kind, len(body) + 4, oid) + body


def bank():
    """One event (100) playing one looping sound at -6 dB with a wave held in the bank, silent from 1000 units."""
    curve = struct.pack('<BH', 2, 3) + b''.join(struct.pack('<ffI', d, v, 4) for d, v in ((0.0, 0.0), (500.0, -0.25), (1000.0, -1.0)))
    sound = struct.pack('<IBIIB', 0x00010001, 0, 7, 4, 0) + bytes(3) + struct.pack('<IIB', 0, 0, 0)
    sound += struct.pack('<BBBfI', 2, 0, 0x3a, -6.0, 0) + struct.pack('<I', 900)
    objects = [thing(wwise.EVENT, 100, struct.pack('<BI', 1, 200)), thing(wwise.ACTION, 200, struct.pack('<HI', wwise.PLAY, 300)),
               thing(wwise.SOUND, 300, sound), thing(14, 900, bytes(9) + curve)]
    hirc = struct.pack('<I', len(objects)) + b''.join(objects)
    chunk = lambda tag, body: tag + struct.pack('<I', len(body)) + body  # noqa: E731
    return chunk(b'HIRC', hirc) + chunk(b'DIDX', struct.pack('<III', 7, 0, 4)) + chunk(b'DATA', b'wave')


def test_each_heard_sound_is_written_once_with_how_it_carries(tmp_path):
    (tmp_path / 'zones').mkdir()
    for zone in ('town', 'city'):
        (tmp_path / 'zones' / (zone + '.json')).write_text(json.dumps({'sounds': [{'event': '00000064', 'at': [1, 0, 1]}]}), encoding='utf-8')
    decoded = []

    def decode(data, out):
        decoded.append(data)
        with open(out, 'wb') as f:
            f.write(b'RIFF')
        return True

    made_sounds.write(str(tmp_path), wwise.Banks([bank()]), decode, log=lambda _: None)
    told = json.loads((tmp_path / 'sounds.json').read_text(encoding='utf-8'))['sounds']
    assert decoded == [b'wave'] and (tmp_path / 'sounds' / '7.wav').is_file()
    assert told == {'00000064': {'file': 'sounds/7.wav', 'volume': 0.5012, 'curve': [[0.0, 1.0], [5.0, 0.75], [10.0, 0.0]]}}
