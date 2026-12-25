"""MELTAN and MELMETAL cry Let's Go's own voice (reports/sound-census-1225): FireRed's 388 cries have none for them."""
import struct
import sys
import os

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'moves'))
import wwise
import import_letsgo_effects as I


def banks(children):
    """An event that plays a switch container (kind 6) over `children` wave ids, one sound object each."""
    b = wwise.Banks.__new__(wwise.Banks)
    kids = list(range(100, 100 + len(children)))
    b.objects = {wwise.short_id('Play_PV0808_00'): (wwise.EVENT, bytes([1]) + struct.pack('<I', 7)),
                 7: (wwise.ACTION, struct.pack('<HI', 0x403, 8)),
                 8: (6, b'\0' * 9 + struct.pack('<I%dI' % len(kids), len(kids), *kids) + b'\0' * 8)}
    for k, wave in zip(kids, children):
        b.objects[k] = (wwise.SOUND, b'\0' * 5 + struct.pack('<I', wave) + b'\0' * 4)
    b.wave = lambda wid: b'wem%d' % wid
    return b


def test_a_voice_is_the_wave_most_of_its_switch_plays():
    assert banks([954821667, 61144109, 954821667]).voice('Play_PV0808_00') == 954821667
    assert banks([954821667]).voice('Play_PV0900_00') is None


def test_setup_writes_the_two_cries_beside_its_effects(tmp_path):
    def decode(data, out):
        with open(out, 'wb') as f:
            f.write(data)
        return True
    written = I.added_cries(banks([5, 6, 5]), decode, str(tmp_path))
    assert written == [388], 'MELMETAL has no event in this bank'
    assert (tmp_path / 'cries' / 'cry-388.wav').read_bytes() == b'wem5'
