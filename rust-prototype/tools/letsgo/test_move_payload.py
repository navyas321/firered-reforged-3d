"""Setup carries the move modules, in their own folder, beside the other import tools (installer/make_payload.py)."""
import importlib.util
import os

HERE = os.path.dirname(os.path.abspath(__file__))
PAYLOAD = os.path.abspath(os.path.join(HERE, '..', '..', '..', 'installer', 'make_payload.py'))


def payload():
    spec = importlib.util.spec_from_file_location('make_payload', PAYLOAD)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_setup_carries_the_move_modules_in_their_folder():
    staged = {payload().staged_name(f) for f in payload().letsgo_files()}
    assert {'import_all.py', 'moves/__init__.py', 'moves/made.py', 'moves/lg.py', 'moves/form.py', 'moves/lg_particles.py'} <= staged
    assert not any(n.startswith('test_') or '/test_' in n for n in staged if '/' in n)
