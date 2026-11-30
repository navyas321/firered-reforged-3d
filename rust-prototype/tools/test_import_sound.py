"""Tests for import_sound.py. Run: python -I tools/test_import_sound.py
The packed-sample decoder is checked against a straightforward second reading of the scheme on made-up data. With
FR3D_TEST_ROM set to a FireRed file (a developer's machine, never CI) every cry is also checked against the decomposition's
own wav of it, sample for sample, and the counts are checked (388 cries, 273 effects and fanfares)."""
import os
import pathlib
import random
import re
import struct
import sys
import tempfile
import wave

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import import_sound as s

STEPS = [0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1]


def wrap(v):
    return ((v + 128) & 255) - 128


def pack(first_samples, indexes, size, freq=10512):
    """A wave as the game stores it: header, then per block of 64: the first sample and 32 step bytes."""
    out = bytearray(struct.pack('<HHIII', 1, 0, freq * 1024, 0, size))
    pos = 0
    for b in range((size + 63) // 64):
        out.append(first_samples[b] & 255)
        # byte 0: only its low nibble is a step; its high nibble is padding
        steps = indexes[pos:pos + 63]
        steps += [0] * (63 - len(steps))
        pos += 63
        out.append(steps[0])
        for k in range(1, 63, 2):
            out.append((steps[k] << 4) | steps[k + 1])
    return bytes(out)


def expect(first_samples, indexes, size):
    out, pos = [], 0
    for b in range((size + 63) // 64):
        v = first_samples[b]
        v = v - 256 if v > 127 else v
        block = [v]
        for st in indexes[pos:pos + 63] + [0] * (63 - len(indexes[pos:pos + 63])):
            v = wrap(v + STEPS[st])
            block.append(v)
        pos += 63
        out += block
    return out[:size]


def test_unpack():
    rnd = random.Random(7)
    for size in (64, 65, 100, 130, 1000, 8184):
        blocks = (size + 63) // 64
        first = [rnd.randrange(256) for _ in range(blocks)]
        idx = [rnd.randrange(16) for _ in range(blocks * 63)]
        data = b'\0' * 5 + pack(first, idx, size)
        got, rate, n = s.unpack_cry(data, 5)
        assert (rate, n) == (10512, size), (rate, n)
        assert got == expect(first, idx, size), size
    # The wrap at 8 bits: 120 plus 49 is -87, not 169.
    first = [120]
    idx = [7] * 63
    assert s.unpack_cry(pack(first, idx, 64), 0)[0][:3] == [120, wrap(169), wrap(218)]
    # Not a packed wave, a wave cut short, a silly size.
    for bad in (struct.pack('<HHIII', 0, 0, 10512 * 1024, 0, 100) + bytes(200),
                struct.pack('<HHIII', 1, 0, 10512 * 1024, 0, 100) + bytes(10),
                struct.pack('<HHIII', 1, 0, 10512 * 1024, 0, 5) + bytes(200)):
        try:
            s.unpack_cry(bad, 0)
        except ValueError:
            continue
        raise AssertionError('a bad wave was taken')


def test_files():
    """The files an importer run names are the ones the game looks for (src/sound.rs): se-<n>.wav, cry-<n>.wav."""
    text = (pathlib.Path(__file__).resolve().parent / 'import_sound.py').read_text(encoding='utf-8')
    for key in ("f'cry-{n}.wav'", "f'se-{number}.wav'", "assets/music/sound"):
        assert key in text, key
    assert s.SONG_COUNT == 347 and s.CRY_COUNT == 388


def test_owner_file():
    rom = os.environ.get('FR3D_TEST_ROM')
    if not rom:
        print('FR3D_TEST_ROM not set: the file checks are skipped')
        return
    ref = pathlib.Path(__file__).resolve().parents[1] / 'reference/pokefirered/sound'
    if not ref.exists():
        print('no decomposition here: the file checks are skipped')
        return
    with tempfile.TemporaryDirectory() as tmp:
        sys.argv = ['import_sound.py', '--rom', rom, '--out', tmp + '/sound', '--provenance', tmp + '/p.json']
        s.main()
        import json
        p = json.loads(pathlib.Path(tmp + '/p.json').read_text())
        assert len(p['cries']) == 388 and not p['failed'], p['failed']
        assert len(p['effects']) == 273, len(p['effects'])
        assert len(p['counts']['silent_in_the_original']) <= 1, p['counts']
        names = re.findall(r'(Cry_\w+)::\s*\.incbin "sound/direct_sound_samples/cries/(\w+)\.bin"', (ref / 'direct_sound_data.inc').read_text())
        order = [l.split()[1] for l in (ref / 'cry_tables.inc').read_text().splitlines() if l.strip().startswith('cry ')][:388]
        wav_of = dict(names)
        for n, name in enumerate(order):
            with wave.open(str(ref / 'direct_sound_samples/cries' / (wav_of[name] + '.wav'))) as w:
                want = [b - 128 for b in w.readframes(w.getnframes())]
            with wave.open(f'{tmp}/sound/cry-{n}.wav') as w:
                raw = w.readframes(w.getnframes())
                got = [v // 256 for v in struct.unpack(f'<{len(raw) // 2}h', raw)]
            assert got == want[:len(got)] and len(got) + 1 == len(want), name
        print('388 of 388 cries equal the decomposition\'s own samples')


if __name__ == '__main__':
    test_unpack()
    test_files()
    test_owner_file()
    print('import_sound tests passed')
