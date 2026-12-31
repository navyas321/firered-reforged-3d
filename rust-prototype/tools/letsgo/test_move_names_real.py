"""What Let's Go's move timelines name, against the player's own files: each effect, model and sound event is there under the move's
spelling, wherever it lies (another move's folder, a shared one). Needs FIRERED_LETSGO_ROMFS; skipped without it."""
import glob
import os

import pytest

import lg_timeline as timeline
from moves import lg, made, wwise

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
SEQUENCES = os.path.join(ROMFS, 'bin', 'battle', 'waza', 'sequence')


@pytest.mark.skipif(not (ROMFS and os.path.isdir(SEQUENCES)), reason="needs the player's Let's Go files")
def test_every_effect_model_and_sound_a_move_names_is_in_the_games_files():
    have = set()
    for where, _, names in os.walk(os.path.join(ROMFS, 'bin', 'battle', 'waza')):
        have.update(os.path.relpath(os.path.join(where, n), ROMFS).replace('\\', '/') for n in names)
    banks = []
    for path in glob.glob(os.path.join(ROMFS, 'bin', 'sound', '**', '*.bnk'), recursive=True):
        with open(path, 'rb') as f:
            banks.append(f.read())
    banks = wwise.Banks(banks) if banks else None
    gone = []
    for path in sorted(glob.glob(os.path.join(SEQUENCES, 'ew[0-9][0-9][0-9].bseq'))):
        with open(path, 'rb') as f:
            data = f.read()
        number = int(os.path.basename(path)[2:5])
        for record in timeline.parse(data)[2]:
            text = timeline.text_at(record.params)
            if text and text.startswith('data:/') and not text.startswith(timeline.CAMERA_DIR) and text[6:] not in have:
                gone.append((number, 'a file'))
        if banks:
            gone += [(number, 'a sound') for s in lg.read(data, number)['steps'] if s['do'] == 'sound' and not banks.waves(s['cue'])]
    assert not gone, 'moves naming what the files do not hold under that spelling: %s' % sorted(set(gone))[:20]


@pytest.mark.skipif(not (ROMFS and os.path.isdir(SEQUENCES)), reason="needs the player's Let's Go files")
def test_solar_beams_sky_shot_is_one_track_with_its_beam_tipped():
    with open(os.path.join(SEQUENCES, 'ew076_attack.bseq'), 'rb') as f:
        move = lg.read(f.read(), 76)
    turns = sorted(s.get('turn') for s in move['steps'] if s['do'] == 'particle_follow_model' and s.get('handle') == 8)
    made.far_cameras(move)
    shot = next(s for s in move['steps'] if s['do'].startswith('camera') and s['at'] == 92)
    assert (shot['node'], shot['pos'], shot['look']) == (5, [200.0, 20.0, 450.0], [0.0, 280.0, 50.0])
    ball = next(s for s in move['steps'] if s['do'] == 'model_place' and s['at'] == 92)
    assert (ball['node'], ball['pos']) == (5, [0.0, 400.0, -50.0])
    assert turns == [[40.0, -10.0, 0.0], [40.0, 10.0, 0.0]]
    assert next(s for s in move['steps'] if s['do'].startswith('camera') and s['at'] == 190)['pos'] == [200.0, 200.0, 350.0]
    assert not [s for s in move['steps'] if s.get('variant') in (111, 113)]


def _cameras(number):
    with open(os.path.join(SEQUENCES, 'ew%03d.bseq' % number), 'rb') as f:
        move = lg.read(f.read(), number)
    made.far_cameras(move)
    return [s for s in move['steps'] if s['do'] == 'camera_to']


def _row(step):
    return step.get('who', 0), step['node'], [int(v) for v in step['pos']], [int(v) for v in step['look']]


@pytest.mark.skipif(not (ROMFS and os.path.isdir(SEQUENCES)), reason="needs the player's Let's Go files")
def test_megahorn_looks_at_the_foe_from_the_lower_tracks_row():
    cameras = _cameras(224)
    assert [_row(s) for s in cameras if s['at'] == 86] == [(1, 5, [280, 80, 320], [0, 20, -50])]
    assert [_row(s) for s in cameras if s['at'] == 35] == [(0, 5, [80, 20, 400], [-5, 10, 80])]
    assert not [s for s in cameras if s['node'] == 0]


@pytest.mark.skipif(not (ROMFS and os.path.isdir(SEQUENCES)), reason="needs the player's Let's Go files")
def test_seismic_toss_lands_on_the_lower_tracks_rows():
    cameras = _cameras(69)
    assert [_row(s)[1:] for s in cameras if s['at'] == 137] == [(0, [300, 50, 450], [0, 20, 0])]
    assert [_row(s)[1:] for s in cameras if s['at'] == 155] == [(15, [350, 30, 500], [0, 0, 0])]
    assert not [s for s in cameras if [int(v) for v in s['pos']] == [300, 230, 900]]


@pytest.mark.skipif(not (ROMFS and os.path.isdir(SEQUENCES)), reason="needs the player's Let's Go files")
def test_every_move_plays_one_track_s_records_all_of_them():
    """A pair's two tracks repeat the whole script (camera, particle scale, places: reports/camera-track-pairs-facts-1228.md). Camera from one
    and the rest from the other is neither. A move that holds the one-target track 10 plays it whole, so 13, 112, 113 and 114 all go
    (`far_cameras`, rule T)."""
    paired, mixed = 0, []
    for path in sorted(glob.glob(os.path.join(SEQUENCES, 'ew*.bseq'))):
        with open(path, 'rb') as f:
            data = f.read()
        name = os.path.basename(path)[:-5]
        try:
            steps = lg.read(data, int(name[2:5]))['steps']
        except (KeyError, ValueError):
            continue
        low = [n for n in (110, 112) if {n, n + 1} <= {s.get('variant') for s in steps}]
        if not low:
            continue
        paired += 1
        move = {'steps': list(steps)}
        made.far_cameras(move)
        gone = {n + 1 for n in low} | ({13, 112, 113, 114} if any(s.get('variant') == 10 for s in steps) else set())
        if move['steps'] != [s for s in steps if s.get('variant') not in gone]:
            mixed.append(name)
    assert paired >= 50 and not mixed, (paired, mixed)
