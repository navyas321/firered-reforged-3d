"""BUG-aa84dea0, Brilliant Diamond's part: a variant, a ball or a person whose making runs out of memory is made again alone (par.run_ordered's
again_alone); a second time the stage ends with a MemoryError that names it, so Setup never ends a success without it or lists it as a kind that
cannot be read. A field idle or a measure that runs out of memory is not taken for a model that has none. Made-up files, as in test_bdsp_goes_on.py;
the process that makes one again is stood in for by one that runs here."""
import concurrent.futures
import contextlib
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bdsp_balls as bb
import bdsp_field_idle
import bdsp_import as bi
import bdsp_people
import bdsp_reader as br
import bdsp_stages as st
import par
import test_bdsp_goes_on as made_up


@pytest.fixture(autouse=True)
def one_core(monkeypatch):
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')

    class Here:
        def submit(self, func, *args):
            future = concurrent.futures.Future()
            try:
                future.set_result(func(*args))
            except BaseException as e:  # noqa: BLE001
                future.set_exception(e)
            return future

    @contextlib.contextmanager
    def pool(n, *a, **kw):
        yield Here()
    monkeypatch.setattr(par, 'pool', pool)


def short_of_memory(monkeypatch, owner, name, of, times):
    """`owner.name` raises MemoryError the first `times` calls whose arguments hold `of`."""
    real, left = getattr(owner, name), [times]

    def flaky(*args, **kw):
        if left[0] and of in repr(args):
            left[0] -= 1
            raise MemoryError()
        return real(*args, **kw)
    monkeypatch.setattr(owner, name, flaky)


def run_variants(monkeypatch, out, times):
    reader = made_up.bu

    def short(read, stop_at=None):
        got = reader(read, stop_at)
        short_of_memory(monkeypatch, got, 'read_kind', "'MonsNo': 152", times)      # inside the look's own `except`
        return got

    monkeypatch.setattr(made_up, 'bu', short)
    return made_up.run(out, [])


def run_balls(monkeypatch, out, times):
    monkeypatch.setattr(bb, 'read_sequence', lambda romfs, s: None)
    monkeypatch.setattr(bb, 'role_spans', lambda s: {})
    monkeypatch.setattr(bb, 'read_ball', lambda romfs, n, spans: (None, [], [], {'Idle': None}, {}))
    monkeypatch.setattr(br, 'write_model', lambda *a: (b'ball' * 4, {}))
    monkeypatch.setattr(br, 'parse_glb', lambda data: None)
    short_of_memory(monkeypatch, bb, 'read_ball', ', %d,' % bb.BALLS[1][0], times)
    entries, failed, _ = bb.write_balls('romfs', str(out))
    assert failed == {}
    return [e['key'] for e in entries]


def run_people(monkeypatch, out, times):
    def make_person(romfs, models, cls, bu_, own_height, measured):
        os.makedirs(os.path.join(models, cls[1]), exist_ok=True)
        with open(os.path.join(models, cls[1], cls[1] + '.glb'), 'wb') as f:
            f.write(b'person')
        return dict(key=cls[1], file='models/%s/%s.glb' % (cls[1], cls[1]), source='bdsp')

    monkeypatch.setattr(bdsp_people, 'make_person', make_person)
    short_of_memory(monkeypatch, bdsp_people, 'make_person', bdsp_people.CLASSES[1][1], times)
    said = []
    failed = bdsp_people.make_people('romfs', str(out), None, log=said.append)
    assert failed == {}
    return said


@pytest.mark.parametrize('run', [run_variants, run_balls, run_people])
def test_once_short_of_memory_it_is_made_again_alone(tmp_path, monkeypatch, capsys, run):
    run(monkeypatch, tmp_path, 1)
    assert 'ran out of memory: made again alone' in capsys.readouterr().out


@pytest.mark.parametrize('run, named', [(run_variants, 'Brilliant Diamond bd0152'), (run_balls, 'ball_' + bb.BALLS[1][1]),
                                        (run_people, bdsp_people.CLASSES[1][1])])
def test_twice_the_stage_ends_and_names_it(tmp_path, monkeypatch, run, named):
    with pytest.raises(MemoryError, match=named):
        run(monkeypatch, tmp_path, 2)


def test_a_field_idle_short_of_memory_is_not_a_model_without_one(monkeypatch):
    def none_left(path):
        raise MemoryError()
    monkeypatch.setattr(bdsp_field_idle, 'field_idle_of', none_left)
    for call in (lambda: st.field_idle_fields(b'', path='x'), lambda: st.field_idle_fields(b'')):
        with pytest.raises(MemoryError):
            call()
