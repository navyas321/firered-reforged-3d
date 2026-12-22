"""music-as-the-gba: the renderer's last stage against FireRed's own sound engine, as properties of tiny hand-made songs (design MUSIC-RENDER-REVIEW,
"What to test"). Each song is one blob the player reads in place (no ROM, no listening): the test builds the pinned renderer's C file with this
patch (tools/music_patch.py) or, with FR3D_MUSIC_UNPATCHED=1, as pinned, which is how every property is first seen failing.

Needs MinGW gcc (as import_music.py does); the tests skip without it."""
import array
import ctypes
import math
import os
import pathlib
import shutil
import subprocess
import tempfile

import pytest

import music_patch

HERE = pathlib.Path(__file__).resolve().parent
GCC = 'C:/msys64/mingw64/bin/gcc.exe'
RATE = 32768
FRAME = 548  # output samples in one engine frame (32768 * 280896 / 2^24 = 548.6)


def _core_source():
    here = [HERE.parent / 'reference' / 'gba-audio-tools' / 'core',
            pathlib.Path(os.environ.get('FR3D_GBA_AUDIO_CORE', ''))]
    for c in here:
        if (c / 'mp2k' / 'mp2k.c').exists():
            return c
    pytest.skip('the pinned renderer source is not here')


@pytest.fixture(scope='module')
def lib():
    if not os.path.exists(GCC):
        pytest.skip('no MinGW gcc')
    core = _core_source()
    work = pathlib.Path(tempfile.mkdtemp(prefix='music-render-'))
    try:
        if os.environ.get('FR3D_MUSIC_UNPATCHED'):
            src = work / 'core'
            shutil.copytree(core, src)
        else:
            src = music_patch.patch_core(core, work / 'core', blep=not os.environ.get('FR3D_MUSIC_NO_BLEP'))
        out = work / 'mp2k.dll'
        env = dict(os.environ, PATH='C:/msys64/mingw64/bin;' + os.environ.get('PATH', ''))
        subprocess.run([GCC, '-shared', '-O2', '-DGBA_AUDIO_BUILD_SHARED', '-I' + str(src), str(src / 'mp2k' / 'mp2k.c'), '-o', str(out)], env=env, check=True)
        dll = ctypes.CDLL(str(out))

        class Cfg(ctypes.Structure):
            _fields_ = [('blob', ctypes.c_void_p), ('blob_size', ctypes.c_uint32), ('hdr_off', ctypes.c_uint32),
                        ('sample_rate', ctypes.c_int), ('loop_count', ctypes.c_int), ('fade_ms', ctypes.c_int)]

        dll.mp2k_new.restype = ctypes.c_void_p
        dll.mp2k_new.argtypes = [ctypes.POINTER(Cfg)]
        dll.mp2k_render.restype = ctypes.c_bool
        dll.mp2k_render.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_int16), ctypes.c_int]
        dll.mp2k_delete.argtypes = [ctypes.c_void_p]
        dll.Cfg = Cfg
        yield dll
    finally:
        shutil.rmtree(work, ignore_errors=True)


# ---- a song blob: header | voice group | samples | tracks (every pointer is an offset into the blob) ----
def u32(v):
    return int(v).to_bytes(4, 'little')


def voice(kind, **k):
    """A 12-byte voice-group entry. kind: 'pcm' 0x00, 'fixed' 0x08, 'sq2' 0x02, 'wave' 0x03; `ptr` is a blob offset."""
    typ = {'pcm': 0x00, 'fixed': 0x08, 'sq2': 0x02, 'wave': 0x03}[kind]
    return dict(typ=typ, ptr=k.get('ptr', 0), duty=k.get('duty', 0), att=k.get('att', 255), dec=k.get('dec', 0), sus=k.get('sus', 255), rel=k.get('rel', 0))


def sample(data, hz, loop=True):
    """A PCM sample: 16-byte header (mode 0, loop flag, mid-C rate x 1024, loop start, end) and the signed bytes."""
    return bytes([0, 0, 0, 0x40 if loop else 0]) + u32(hz * 1024) + u32(0) + u32(len(data)) + bytes(v & 0xFF for v in data)


def song(tracks, voices, blobs, reverb=0):
    """`tracks`: bytes per track; `voices`: entries of voice(); `blobs`: byte strings the voices point at by index ('ptr' = ('blob', i))."""
    head = 8 + 4 * len(tracks)
    bank = head
    pos = bank + 12 * len(voices)
    blob_at = []
    for b in blobs:
        blob_at.append(pos)
        pos += len(b)
    track_at = []
    for t in tracks:
        track_at.append(pos)
        pos += len(t)
    out = bytearray(bytes([len(tracks), 0, 0, reverb]) + u32(bank))
    for a in track_at:
        out += u32(a)
    for v in voices:
        ptr = blob_at[v['ptr'][1]] if isinstance(v['ptr'], tuple) else v['ptr']
        out += bytes([v['typ'], 60, 0, 0]) + u32(ptr if v['typ'] != 0x02 else v['duty']) + bytes([v['att'], v['dec'], v['sus'], v['rel']])
    for b in blobs:
        out += b
    for t in tracks:
        out += t
    return bytes(out)


def prog(n):
    return bytes([0xBD, n])


def vol(v):
    return bytes([0xBE, v])


def prio(v):
    return bytes([0xBA, v])


def tie(key, vel=127):
    return bytes([0xCF, key, vel])


def note(key, ticks, vel=127):
    return bytes([0xCF + ticks, key, vel])


def delay(ticks):
    return bytes([0x80 + ticks])


FINE = bytes([0xB1])
HOLD = delay(24) * 40 + FINE  # long enough for every test


def render(lib, blob, frames):
    keep = ctypes.create_string_buffer(blob, len(blob))
    cfg = lib.Cfg(ctypes.cast(keep, ctypes.c_void_p), len(blob), 0, RATE, 0, 0)
    p = lib.mp2k_new(ctypes.byref(cfg))
    assert p, 'the player refused the blob'
    buf = (ctypes.c_int16 * (2 * frames))()
    lib.mp2k_render(p, buf, 2 * frames)
    lib.mp2k_delete(p)
    a = array.array('h', bytes(buf))
    return list(a[0::2]), list(a[1::2])


RAMP = [v for v in range(-100, 100, 2)]


def test_a_sampled_voice_is_held_at_13379_hz_not_smoothed(lib):
    # A ramp at mid-C rate 13379 Hz: FireRed steps it one sample per mix sample and the converter holds each, so the output changes
    # only 13379 times a second (every 2.45 output samples); smoothing it changes it on every output sample.
    v = [voice('pcm', ptr=('blob', 0))]
    blob = song([prog(0) + vol(127) + tie(60) + HOLD], v, [sample(RAMP, 13379)])
    left, _ = render(lib, blob, 6000)
    window = left[2000:5000]
    changes = sum(1 for a, b in zip(window, window[1:]) if a != b) / (len(window) - 1)
    assert 0.33 < changes < 0.47, f'{changes:.3f} changes per output sample; FireRed holds each of 13379 a second (0.408)'


def test_a_fixed_rate_voice_plays_its_own_bytes_and_nothing_between(lib):
    levels = [64, -64, 32, -32]
    v = [voice('fixed', ptr=('blob', 0))]
    blob = song([prog(0) + vol(127) + tie(60) + HOLD], v, [sample(levels * 40, 13379)])
    left, _ = render(lib, blob, 8000)
    seen = set(left[2000:7000])
    assert len(seen) <= 5, f'{len(seen)} different output values from a sample of 4 values: the voice is smoothed'


def _tracks(n, volumes, first=prog(0)):
    return [first + vol(volumes[i]) + tie(60, 100) + HOLD for i in range(n)]


FLAT = [64] * 64


def test_at_most_five_sampled_voices_sound_and_the_sixth_note_is_dropped(lib):
    v = [voice('pcm', ptr=('blob', 0))]
    five = song(_tracks(5, [40] * 5), v, [sample(FLAT, 13379)])
    six = song(_tracks(6, [40, 40, 40, 40, 40, 127]), v, [sample(FLAT, 13379)])
    a, _ = render(lib, five, 4000)
    b, _ = render(lib, six, 4000)
    assert a[2500:3500] == b[2500:3500], 'a sixth sampled voice was heard: FireRed has five and drops the later track on a tie'


def test_a_new_note_takes_the_released_voice_before_any_held_one(lib):
    # Four held notes and one that ends at tick 2 with a slow release; at tick 10 a sixth note starts: FireRed's five voices are all in use,
    # and it takes the released one, so the tail is cut at once and the level is that of five held notes.
    v = [voice('pcm', ptr=('blob', 0), rel=250)]
    held = [prog(0) + vol(40) + tie(60, 100) + HOLD for _ in range(4)]
    tail = prog(0) + vol(40) + note(60, 2, 100) + HOLD
    late = prog(0) + vol(40) + delay(10) + tie(60, 100) + HOLD
    cut = song(held + [tail, late], v, [sample(FLAT, 13379)])
    five = song(_tracks(5, [40] * 5), v, [sample(FLAT, 13379)])
    a, _ = render(lib, cut, FRAME * 30)
    b, _ = render(lib, five, FRAME * 30)
    window = slice(FRAME * 20, FRAME * 24)
    mean = lambda x: sum(x[window]) / (window.stop - window.start)
    assert abs(mean(a) - mean(b)) <= 0.01 * abs(mean(b)), f'{mean(a):.1f} against {mean(b):.1f}: the released voice rang on'


def _goertzel(x, freq):
    w = 2 * math.pi * freq / RATE
    c = 2 * math.cos(w)
    s1 = s2 = 0.0
    for v in x:
        s0 = v + c * s1 - s2
        s2, s1 = s1, s0
    return math.sqrt(max(0.0, s1 * s1 + s2 * s2 - c * s1 * s2)) * 2 / len(x)


def test_a_square_lead_has_no_false_tones_louder_than_25_db_under_it(lib):
    v = [voice('sq2', duty=2, att=0, dec=0, sus=15, rel=0)]
    blob = song([prog(0) + vol(127) + tie(93, 127) + HOLD], v, [])  # key 93 = 1760 Hz (a square's key 69 is 440 Hz)
    left, _ = render(lib, blob, RATE + 4000)
    x = left[4000:4000 + RATE]
    hann = [v * (0.5 - 0.5 * math.cos(2 * math.pi * i / (len(x) - 1))) for i, v in enumerate(x)]
    fundamental = _goertzel(hann, 1760.0)
    assert fundamental > 50, 'the square is not sounding'
    worst = 0.0
    for k in range(3, 200, 2):
        f = 1760.0 * k
        alias = abs(f - RATE * round(f / RATE))
        if alias < 50 or any(abs(alias - 1760.0 * j) < 2.0 for j in range(1, 10, 2)):
            continue
        worst = max(worst, _goertzel(hann, alias))
    assert 20 * math.log10(fundamental / worst) >= 45.0, f'a false tone only {20 * math.log10(fundamental / worst):.1f} dB under the note'


def test_the_wave_channel_is_a_staircase_not_a_smooth_ramp(lib):
    nibbles = list(range(16)) * 2
    wave = bytes((nibbles[i] << 4) | nibbles[i + 1] for i in range(0, 32, 2))
    v = [voice('wave', ptr=('blob', 0), att=0, dec=0, sus=15, rel=0)]
    blob = song([prog(0) + vol(127) + tie(33, 127) + HOLD], v, [wave])  # a low key: about 37 output samples to a step
    left, _ = render(lib, blob, 9000)
    x = left[2000:8000]
    flat = sum(1 for a, b in zip(x, x[1:]) if abs(a - b) <= 2) / (len(x) - 1)
    assert flat >= 0.5, f'only {flat:.2f} of the output is flat: the steps are smoothed into ramps'


def test_a_sampled_voice_at_key_60_plays_at_the_header_rate(lib):
    # No regression of what already matched: a 100-sample ramp loop at 13379 Hz wraps 133.8 times a second.
    ramp = list(range(-100, 100, 2))
    v = [voice('pcm', ptr=('blob', 0))]
    blob = song([prog(0) + vol(127) + tie(60) + HOLD], v, [sample(ramp, 13379)])
    left, _ = render(lib, blob, RATE + 1000)
    x = left[1000:1000 + RATE]
    high = 0.5 * max(x)
    wraps, seen_high = 0, False
    for s in x:
        if s > high:
            seen_high = True
        elif s < -high and seen_high:
            wraps, seen_high = wraps + 1, False
    assert abs(wraps - 133.8) <= 3, wraps


def test_the_reverb_comes_back_after_six_and_seven_engine_frames_of_the_13379_hz_mix(lib):
    # An impulse with the reverb on: the two taps are 6 and 7 frames of 224 mix samples back, 3292 and 3841 output samples.
    v = [voice('pcm', ptr=('blob', 0))]
    impulse = sample([127] + [0] * 31, 13379, loop=False)
    blob = song([prog(0) + vol(127) + note(60, 1, 127) + HOLD], v, [impulse], reverb=0x80 | 100)
    left, _ = render(lib, blob, 8000)
    hits = [i for i, s in enumerate(left) if abs(s) > 50]
    first = hits[0]
    echoes = [i for i in hits if i > first + 200]
    first_echo = echoes[0] - first
    second = [i for i in echoes if i > echoes[0] + 100][0] - first
    assert abs(first_echo - 3292) <= 5 and abs(second - 3841) <= 5, (first_echo, second)


def test_every_song_and_effect_gets_the_same_one_gain_with_saturation():
    loud = array.array('h', [20000, -20000, 100, -100]).tobytes()
    out = array.array('h', music_patch.with_gain(loud))
    assert list(out) == [32767, -32768, round(100 * music_patch.FIRERED_GAIN), round(-100 * music_patch.FIRERED_GAIN)]
    assert music_patch.FIRERED_GAIN == 2.2


def test_the_importers_and_the_payload_use_the_patch_and_the_gain():
    tools = HERE
    music = (tools / 'import_music.py').read_text(encoding='utf-8')
    sound = (tools / 'import_sound.py').read_text(encoding='utf-8')
    payload = (tools.parent.parent / 'installer' / 'make_payload.py').read_text(encoding='utf-8')
    assert 'music_patch.with_gain' in music and 'music_patch.with_gain' in sound
    assert 'music_patch.patch_core' in music and 'music_patch.patch_core' in payload


def test_the_patched_copy_the_renderer_is_built_from_goes_when_the_build_ends():
    """temp-leftovers: each build left a gba-audio-core-* copy in Temp."""
    for name in ('import_music.py', 'import_sound.py'):
        text = (HERE / name).read_text(encoding='utf-8')
        assert 'mkdtemp' not in text, name
        assert "with tempfile.TemporaryDirectory(prefix='gba-audio-core-')" in text, name
