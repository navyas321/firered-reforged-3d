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


def midi_seconds(path):
    """The length of a standard MIDI file in seconds (its last event, at its tempo changes)."""
    b = path.read_bytes()
    div, ntr = struct.unpack('>H', b[12:14])[0], struct.unpack('>H', b[10:12])[0]
    at, tempos, last = 14, [], 0
    for _ in range(ntr):
        ln = struct.unpack('>I', b[at + 4:at + 8])[0]
        p, end, t, run = at + 8, at + 8 + ln, 0, 0
        while p < end:
            v = 0
            while True:
                c = b[p]
                p += 1
                v = (v << 7) | (c & 127)
                if not c & 128:
                    break
            t += v
            st = b[p]
            if st == 0xFF:
                ty = b[p + 1]
                p += 2
                n = 0
                while True:
                    c = b[p]
                    p += 1
                    n = (n << 7) | (c & 127)
                    if not c & 128:
                        break
                if ty == 0x51:
                    tempos.append((t, int.from_bytes(b[p:p + 3], 'big')))
                p += n
            elif st in (0xF0, 0xF7):
                p += 1
                n = 0
                while True:
                    c = b[p]
                    p += 1
                    n = (n << 7) | (c & 127)
                    if not c & 128:
                        break
                p += n
            else:
                if st & 128:
                    run = st
                    p += 1
                p += 1 if (run & 0xF0) in (0xC0, 0xD0) else 2
        last = max(last, t)
        at = end
    tempos.sort()
    cur, prev, sec = 500000, 0, 0.0
    for t, tp in tempos:
        if t > last:
            break
        sec += (t - prev) * cur / div / 1e6
        prev, cur = t, tp
    return sec + (last - prev) * cur / div / 1e6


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
        # Ruling 3 of the 0.11.0 cut: each rendered effect's and fanfare's length against the decomposition's own table.
        decomp = ref.parent
        songs = [l.split()[1].rstrip(',') for l in (ref / 'song_table.inc').read_text().splitlines() if l.strip().startswith('song')]
        table = {}
        for m in re.finditer(r'\{\s*(MUS_\w+),\s*(\d+)\s*\}', (decomp / 'src/sound.c').read_text()):
            table[m.group(1).lower()] = int(m.group(2)) / 60
        assert len(table) == 14, table
        seconds = {int(n): v['seconds'] for n, v in p['effects'].items()}
        by_name = {songs[n]: sec for n, sec in seconds.items()}
        for name, wait in table.items():
            # The wait is the table's number; the song sounds for about as long (a sound's tail may run over it, and the
            # last notes may be shorter), never more than 0.6 s short of it or 0.3 s over it.
            assert -0.3 <= wait - by_name[name] <= 0.6, (name, wait, by_name[name])
        # The decomposition's MIDI of each entry gives every effect a length (the music was written to it).
        checked = 0
        for n, sec in seconds.items():
            mid = decomp / 'sound/songs/midi' / (songs[n] + '.mid')
            if mid.exists():
                checked += 1
                written = midi_seconds(mid)
                # Never longer than it was written (plus a release tail); never more than 1.5 s shorter, unless it was
                # written longer than 10 s (a long song may end in silence, which Setup cuts: the Poke Flute's 51 s).
                assert sec - written <= 0.5 and (written > 10 or written - sec <= 1.5), (songs[n], sec, written)
        print(f'lengths compared: {len(table)} of {len(seconds)} against the fanfare table, {checked} of {len(seconds)} against the decomposition MIDI files')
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


def test_join_repeat():
    """WS-8: the second pass's last FADE frames are blended into the first pass's last frames, so the jump from the end of the repeat back to
    its start lands on the sample that always came next, and nothing before the blend changes."""
    import array
    once, twice = 3000, 5600
    pcm = array.array('h', [((i * 37) % 2001) - 1000 for i in range(2 * twice)])
    out = array.array('h')
    out.frombytes(s.join_repeat(pcm.tobytes(), once, twice))
    assert len(out) == len(pcm)
    assert list(out[:2 * (twice - s.FADE)]) == list(pcm[:2 * (twice - s.FADE)]), 'before the blend nothing changes'
    assert list(out[2 * twice - 2:2 * twice]) == list(pcm[2 * once - 2:2 * once]), 'the last frame is the first pass last frame'
    half = s.FADE // 2
    for c in (0, 1):
        want = round(pcm[2 * (twice - s.FADE + half - 1) + c] * 0.5 + pcm[2 * (once - s.FADE + half - 1) + c] * 0.5)
        assert abs(out[2 * (twice - s.FADE + half - 1) + c] - want) <= 1, 'halfway through the blend, the mean of the two passes'
    assert s.REPEAT_MIN > s.FADE, 'a repeat is longer than its blend'


if __name__ == '__main__':
    test_unpack()
    test_join_repeat()
    test_files()
    test_owner_file()
    print('import_sound tests passed')
