"""memory-left-out: a making step that runs out of memory is never a thing left out under a broad except: it is made again, and out of memory
twice ends the run naming it. Made-up files. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_memory_left_out.py"""
import ast
import concurrent.futures
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gfbanm  # noqa: E402
import par  # noqa: E402


def short(times, then='made'):
    left = [times]

    def make(*a, **k):
        if left[0]:
            left[0] -= 1
            raise MemoryError('made up')
        return then
    return make


def test_a_motion_file_read_out_of_memory_is_no_file_that_is_none(monkeypatch):
    monkeypatch.setattr(gfbanm, 'load', short(1))
    with pytest.raises(MemoryError):
        gfbanm.is_gfbanm(b'')


# (file, what the try reads): the broad handlers that made a thing missing
GUARDED = [('import_letsgo_rooms.py', 'gfbmdl.bone_names'), ('import_letsgo_rooms.py', 'material_anim.decode'), ('import_letsgo_rooms.py', 'model(key)'),
           ('anim_names.py', 'gfbanm.load'), ('gfbanm.py', 'load(d)'), ('gfbanm.py', 't.tables'), ('eye_steps.py', '_track_at'),
           ('import_letsgo_balls.py', 'made_alone(')]


@pytest.mark.parametrize('name, reads', GUARDED)
def test_a_broad_handler_passes_memory_on(name, reads):
    with open(os.path.join(HERE, name), encoding='utf-8') as f:
        source = f.read()
    found = 0
    for node in ast.walk(ast.parse(source)):
        if not isinstance(node, ast.Try) or reads not in '\n'.join(ast.get_source_segment(source, s) for s in node.body):
            continue
        kinds = [ast.unparse(h.type) if h.type else '' for h in node.handlers]
        if 'Exception' not in kinds:
            continue
        found += 1
        before = node.handlers[:kinds.index('Exception')]
        assert any(h.type and ast.unparse(h.type) == 'MemoryError' and isinstance(h.body[-1], ast.Raise) for h in before), (name, node.lineno)
    assert found, (name, reads)


@pytest.mark.parametrize('times', [1, 2])
def test_a_ball_out_of_memory_is_made_again_or_ends_the_run(monkeypatch, tmp_path, times):
    import import_letsgo_balls as balls
    pack = tmp_path / 'pack'
    pack.write_bytes(b'x')
    monkeypatch.setattr(balls, 'ROOT', str(tmp_path))
    monkeypatch.setattr(balls, 'BALLS', [('poke', 'ob0001_00')])
    monkeypatch.setattr(balls, 'pack_path', lambda romfs, p: str(pack))
    monkeypatch.setattr(balls, 'ball_clips', lambda p: {})
    monkeypatch.setattr(balls, 'own_balls', lambda *a: [])
    monkeypatch.setattr(balls.model_records, 'kept', lambda *a: None)
    monkeypatch.setattr(balls.model_records, 'keep', lambda *a: None)
    class Inline:      # the new process of a unit made again, here in this one (the stand-ins cannot cross into a worker)
        def __init__(self, *a, **k):
            pass

        def __enter__(self):
            return self

        def __exit__(self, *a):
            return False

        def submit(self, func, unit):
            done = concurrent.futures.Future()
            try:
                done.set_result(func(unit))
            except BaseException as e:  # noqa: BLE001
                done.set_exception(e)
            return done
    monkeypatch.setattr(par, 'pool', Inline)
    again = short(times)

    def convert(src, dst, **k):
        again()
        open(dst, 'wb').close()
        return {'clips': []}
    monkeypatch.setattr(balls.char2glb, 'convert', convert)
    if times == 2:
        with pytest.raises(MemoryError, match='ball_poke ran out of memory'):
            balls.main('romfs')
    else:
        balls.main('romfs')
        assert (tmp_path / 'assets' / 'models' / 'ball_poke' / 'ball_poke.glb').is_file()
