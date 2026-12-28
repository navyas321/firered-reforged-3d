"""Setup made Let's Go's moves one after another (10.6 minutes on an update). Side by side they write the same files."""
import builtins
import hashlib
import os
import sys

from moves import made
from test_move_lg import record, timeline


def files(folder):
    return {os.path.relpath(os.path.join(dp, f), folder): hashlib.sha1(open(os.path.join(dp, f), 'rb').read()).hexdigest()
            for dp, _d, fs in os.walk(folder) for f in fs}


def game(tmp_path):
    waza = tmp_path / 'waza'
    (waza / 'sequence').mkdir(parents=True)
    whole = timeline(record(30, 30, 10, 0x14, (0, 41)))
    for number in (26, 45, 50, 51, 52, 53):
        data = timeline(record(5, 5, 1, 0x7f, (1,))) if number == 50 else whole      # 0x7f: a record nobody reads
        (waza / 'sequence' / ('ew%03d.bseq' % number)).write_bytes(data)
    (waza / 'sequence' / 'ew052_attack.bseq').write_bytes(whole)                        # a two-turn move
    (waza / 'sequence' / 'ew054.bseq').write_bytes(b'torn')
    return waza, {'particles': {}, 'models': {}, 'moves': {str(n): {} for n in (26, 45, 50, 51, 52, 53, 54)}}


def test_four_workers_write_what_one_writes_and_name_the_move_that_does_not_read(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    waza, manifest = game(tmp_path)
    one = made.make(str(waza), str(tmp_path / 'one'), manifest, workers=1)
    said = capsys.readouterr().out
    four = made.make(str(waza), str(tmp_path / 'four'), manifest, workers=4)
    assert four == one and one and files(tmp_path / 'four') == files(tmp_path / 'one')
    out = capsys.readouterr().out
    assert 'move not made: ew054' in said and 'move not made: ew054' in out


def test_moves_that_saved_one_name_differently_are_made_once_more_in_their_order(tmp_path, monkeypatch):
    again = []
    monkeypatch.setattr(made, '_one', lambda *a: again.append(a[5]) or True)
    monkeypatch.setattr(made.par, 'run_ordered', lambda func, units, **how: [
        (1, True, False, '', {'a.png': 'x'}), (2, True, False, '', {'b.png': 'y'}), (3, True, False, '', {'a.png': 'z', 'b.png': 'y'})])
    units = [(n, [('ew%03d' % n, str(n))]) for n in (1, 2, 3)]
    given = (None, str(tmp_path), {}, None, False, None)
    assert made._side_by_side(given, units, 3) == [(n, True, False) for n in (1, 2, 3)]
    assert again == [1, 3]


def test_a_workers_pictures_and_sounds_are_written_whole(tmp_path, monkeypatch):
    from PIL import Image
    Image.init()
    monkeypatch.setattr(Image.Image, 'save', Image.Image.save)      # put back after
    made._save_whole()
    path = tmp_path / 'p.png'
    for shade in (3, 3, 9):
        Image.new('L', (2, 2), shade).save(str(path))
        with Image.open(path) as img:
            assert img.getpixel((0, 0)) == shade
    assert list(made._WROTE) == [os.path.abspath(path)]
    wave = made._whole_wave(lambda data, out: open(out, 'wb').write(data) > 0)
    assert wave(b'sound', str(tmp_path / 's.wav')) and (tmp_path / 's.wav').read_bytes() == b'sound'
    assert sorted(os.listdir(tmp_path)) == ['p.png', 's.wav']


def test_effect_models_are_made_by_the_pool_and_one_that_does_not_read_is_named(tmp_path, monkeypatch):
    import import_letsgo_effects as effects
    asked = {}

    def run(func, jobs, finished, **how):
        asked.update(how, jobs=len(jobs))
        for i, job in reversed(list(enumerate(jobs))):      # they finish in any order
            finished(i, job, (['Play'], [], None) if 'good' in job[1] else (None, None, 'ValueError torn'))
    monkeypatch.setattr(effects.par, 'run_ordered', run)
    wanted = {name: {'file': name + '.gfbmdl', 'animation': None} for name in ('good_a', 'bad', 'good_b')}
    models, failed = effects.make_models('romfs', str(tmp_path), wanted)
    assert sorted(models) == ['good_a', 'good_b'] and failed == {'bad': 'ValueError torn'}
    assert asked['jobs'] == 3 and asked['memory'] and models['good_a']['file'] == 'models/good_a.glb'


def reading(names):
    """A particle file's reading with a picture a name, and its bytes."""
    pictures = {n: dict(w=4, h=4, fmt=0x0b01 if n != 'odd' else 0x7f01, size=512, mip0=512 * i, block_h=1) for i, n in enumerate(names)}
    return bytearray(512 * len(names)), dict(bntx=(0, 512 * len(names)), pictures=pictures)


def test_pictures_decoded_side_by_side_are_the_ones_decoded_one_by_one(tmp_path, monkeypatch, capsys):
    import import_letsgo_effects as effects
    data, r = reading(['b', 'odd', 'a'])
    wanted = {('a', ''), ('a', 'mm'), ('b', ''), ('odd', '')}
    got = {}
    for name, workers in (('one', '1'), ('four', '4')):
        monkeypatch.setenv('FR3D_IMPORT_WORKERS', workers)
        out = tmp_path / name / 'pictures'
        out.mkdir(parents=True)
        saved, later = {}, None if name == 'one' else []
        named = effects.export_pictures(data, r, wanted, str(out), {}, saved, later)
        if later is not None:
            assert os.listdir(out) == [], 'decoded only once every picture has its name'
            effects.save_later(str(out), later, saved)
        said = [line for line in capsys.readouterr().out.splitlines() if not line.startswith("pictures timing:")]
        got[name] = named, list(saved.items()), files(out), said
    assert got['four'] == got['one']
    assert len(got['one'][2]) == 3 and any("picture not made: odd" in line for line in got["one"][3])


def test_the_sounds_setup_hands_over_reach_the_workers(tmp_path, monkeypatch, capsys):
    """Setup gives make() the decoder of the game's own banks (wwise.of_game): functions made inside it, which no process can be handed. The
    workers, started afresh on this PC, make it again from the banks' folder; the whole step runs to its end."""
    banks = tmp_path / 'banks'
    banks.mkdir()
    (banks / 'one.bnk').write_bytes(b'')
    monkeypatch.setenv(made.wwise.DECODER, sys.executable)
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    waza, manifest = game(tmp_path)
    sounds = made.wwise.of_game(str(banks))
    assert sounds and made.make(str(waza), str(tmp_path / 'out'), manifest, sounds=sounds, sounds_in=str(banks), workers=2)
    assert 'move not made: ew054' in capsys.readouterr().out


def test_every_move_left_out_is_named_and_the_step_counts_them(tmp_path, monkeypatch, capsys):
    """The gate dropped 53 moves in silence and the step ended 0, looking whole."""
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    waza, manifest = game(tmp_path)
    for workers, name in ((1, 'one'), (4, 'four')):
        done = made.make(str(waza), str(tmp_path / name), manifest, workers=workers)
        said = capsys.readouterr().out
        assert 'move held by its gate: ew050: ' in said, said
        assert 'moves: %d made of 7 given' % len(done) in said, said


def test_a_move_that_is_neither_made_nor_named_is_printed_and_counted(tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(made, 'SETUP_MOVES', 'gated')
    waza, manifest = game(tmp_path)
    real = made._side_by_side
    monkeypatch.setattr(made, '_side_by_side', lambda given, units, workers: real(given, units, workers)[1:])
    done = made.make(str(waza), str(tmp_path / 'out'), manifest, workers=1)
    said = capsys.readouterr().out
    assert 26 not in done and 'move 26 lost: no gate names it' in said and ', 1 lost' in said, said


def saving(monkeypatch):
    """A worker's way of saving, for the length of a test."""
    from PIL import Image
    Image.init()
    monkeypatch.setattr(Image.Image, 'save', Image.Image.save)      # put back after
    made._save_whole()
    monkeypatch.setattr(made.time, 'sleep', lambda _s: None)
    return lambda shade, path: Image.new('L', (2, 2), shade).save(str(path))


def test_a_shared_picture_another_worker_holds_is_asked_for_again(tmp_path, monkeypatch):
    """EARTHQUAKE was dropped whole: Windows denies the read of a picture another worker is putting in place."""
    save, path, held = saving(monkeypatch), tmp_path / 'p.png', [None, None]
    save(3, path)
    real = builtins.open

    def busy(file, *a, **k):
        if str(file) == str(path) and held:
            held.pop()
            raise PermissionError(13, 'Permission denied', str(file))
        return real(file, *a, **k)
    monkeypatch.setattr(builtins, 'open', busy)
    save(3, path)                                                    # the second move's save of the same picture
    assert not held and os.listdir(tmp_path) == ['p.png']


def test_a_picture_that_came_to_stand_meanwhile_is_not_put_over(tmp_path, monkeypatch):
    """Both workers found no picture; the one that is second must not take the first one's from under its readers."""
    save, path = saving(monkeypatch), tmp_path / 'p.png'
    save(3, path)
    there, looked = os.path.isfile, []
    monkeypatch.setattr(made.os.path, 'isfile', lambda p: there(p) if str(p) != str(path) or looked else looked.append(1) is not None)
    monkeypatch.setattr(made.os, 'replace', lambda *a: (_ for _ in ()).throw(AssertionError('put over a standing picture')))
    save(3, path)
    assert looked and os.listdir(tmp_path) == ['p.png']


def test_a_save_that_fails_on_a_picture_that_stands_does_not_lose_the_move(tmp_path, monkeypatch):
    save, path = saving(monkeypatch), tmp_path / 'p.png'
    save(3, path)
    stood = path.read_bytes()

    def denied(*_a):
        raise PermissionError(13, 'Permission denied', str(path))
    monkeypatch.setattr(made.os, 'replace', denied)
    save(9, path)
    assert path.read_bytes() == stood and os.listdir(tmp_path) == ['p.png']
    # (and it is said to the pool: two contents under one name are made again one after another)
    assert made._WROTE[os.path.abspath(path)] != __import__('hashlib').sha1(stood).hexdigest()
