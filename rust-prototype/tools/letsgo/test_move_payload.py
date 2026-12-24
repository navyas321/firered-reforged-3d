"""Setup carries the move modules, in their own folder, beside the other import tools (installer/make_payload.py)."""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PAYLOAD = os.path.abspath(os.path.join(HERE, '..', '..', '..', 'installer', 'make_payload.py'))


def payload():
    spec = importlib.util.spec_from_file_location('make_payload', PAYLOAD)
    module = importlib.util.module_from_spec(spec)
    path = list(sys.path)
    try:
        spec.loader.exec_module(module)
    finally:
        sys.path[:] = path      # it puts the tools' folders first, and the worker processes of a later test take the path they are given
    return module


def test_setup_carries_the_move_modules_in_their_folder():
    staged = {payload().staged_name(f) for f in payload().letsgo_files()}
    assert {'import_all.py', 'moves/__init__.py', 'moves/made.py', 'moves/lg.py', 'moves/form.py', 'moves/lg_particles.py'} <= staged
    assert not any(n.startswith('test_') or '/test_' in n for n in staged if '/' in n)
