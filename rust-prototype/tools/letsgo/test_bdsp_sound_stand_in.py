"""1.0.0 candidate, 12-17: Setup ships no fmod_toolkit, so the Brilliant Diamond importer puts a stand-in for it in sys.modules before
UnityPy is imported. Its second UnityPy use asked importlib.util.find_spec again, which raises ValueError for a module whose __spec__ is
None, and Setup's Brilliant Diamond stage stopped. These tests run the stand-in twice with no fmod_toolkit installed."""
import importlib.util
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bdsp_unity as bu


def _without_fmod(fn):
    saved = sys.modules.pop('fmod_toolkit', None)
    real_find_spec = importlib.util.find_spec

    def find_spec(name, *a, **k):
        if name == 'fmod_toolkit':
            m = sys.modules.get(name)
            if m is not None and getattr(m, '__spec__', None) is None:
                raise ValueError('fmod_toolkit.__spec__ is None')   # what importlib does for the stand-in
            return None if m is None else m.__spec__
        return real_find_spec(name, *a, **k)

    importlib.util.find_spec = find_spec
    try:
        return fn()
    finally:
        importlib.util.find_spec = real_find_spec
        sys.modules.pop('fmod_toolkit', None)
        if saved is not None:
            sys.modules['fmod_toolkit'] = saved


def test_the_sound_stand_in_can_be_put_in_place_twice():
    def run():
        bu._sound_stand_in()
        first = sys.modules['fmod_toolkit']
        bu._sound_stand_in()                                          # the second UnityPy use: must not raise
        assert sys.modules['fmod_toolkit'] is first
        assert isinstance(first, bu._NoSound)
    _without_fmod(run)


def test_the_old_check_raised_on_the_second_call():
    def run():
        bu._sound_stand_in()
        try:
            importlib.util.find_spec('fmod_toolkit')
        except ValueError:
            return
        raise AssertionError('the stand-in in sys.modules should make find_spec raise, as it did in Setup')
    _without_fmod(run)


def test_an_installed_fmod_toolkit_is_left_alone():
    class Real:
        __spec__ = object()
    saved = sys.modules.get('fmod_toolkit')
    sys.modules['fmod_toolkit'] = Real
    try:
        bu._sound_stand_in()
        assert sys.modules['fmod_toolkit'] is Real
    finally:
        if saved is None:
            sys.modules.pop('fmod_toolkit', None)
        else:
            sys.modules['fmod_toolkit'] = saved


if __name__ == '__main__':
    for n, f in sorted(globals().items()):
        if n.startswith('test_'):
            f()
            print('ok', n)
