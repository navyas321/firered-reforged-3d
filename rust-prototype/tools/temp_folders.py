"""temp-leftovers (12-21): one place for the tests' temp folders. The run has a folder of its own in Temp, each test one inside it, and tempfile.tempdir with
TMPDIR / TEMP / TMP point there, so the folders a test, the code it calls or a process it starts make (tempfile.mkdtemp) go when the test ends; what a module or
a setUpClass made goes when the run ends. The run's folder is fr3d-tests-<pid>: a run that was killed leaves that one folder, and the next run removes it once
its pid is gone (owner 12-22: 21,068 folders in Temp). Loaded by the conftest.py beside the tests."""
import os
import re
import shutil
import sys
import tempfile

import pytest

_NAMES = ('TMPDIR', 'TEMP', 'TMP')


def _point(folder):
    """Temp is `folder` from here; returns what puts it back."""
    was = (tempfile.tempdir, {n: os.environ.get(n) for n in _NAMES})
    tempfile.tempdir = folder
    os.environ.update({n: folder for n in _NAMES})

    def back():
        tempfile.tempdir = was[0]
        for n, v in was[1].items():
            if v is None:
                os.environ.pop(n, None)
            else:
                os.environ[n] = v
    return back


_OURS = re.compile(r'fr3d-(?:tests-|run-[A-Za-z0-9_.-]+-)(\d+)$')


def _alive(pid):
    """Whether a process of this number runs (never `os.kill(pid, 0)` on Windows: that ends it)."""
    if sys.platform != 'win32':
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return False
        except OSError:
            pass
        return True
    import ctypes
    from ctypes import wintypes
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    k.OpenProcess.restype = wintypes.HANDLE
    handle = k.OpenProcess(0x1000, False, pid)               # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return ctypes.get_last_error() != 87                 # 87: no such process; anything else (access denied) is a process
    code = wintypes.DWORD()
    got = k.GetExitCodeProcess(wintypes.HANDLE(handle), ctypes.byref(code))
    k.CloseHandle(wintypes.HANDLE(handle))
    return not got or code.value == 259                      # STILL_ACTIVE


def _sweep(base):
    """The folders of ended runs under `base`, and under its parent when `base` is itself a run's folder (tools/run-watch.sh)."""
    for folder in [base] + ([os.path.dirname(base)] if _OURS.match(os.path.basename(base)) else []):
        try:
            names = os.listdir(folder)
        except OSError:
            continue
        for name in names:
            got = _OURS.match(name)
            if got and not _alive(int(got[1])):
                shutil.rmtree(os.path.join(folder, name), ignore_errors=True)


def pytest_configure(config):
    if hasattr(config, '_fr3d_temp'):
        return
    base = tempfile.gettempdir()
    _sweep(base)
    root = os.path.join(base, 'fr3d-tests-%d' % os.getpid())
    shutil.rmtree(root, ignore_errors=True)              # an earlier process of this number
    os.makedirs(root, exist_ok=True)
    # pytest makes tmp_path's root on first use, under whatever temp is then: the run's folder, never one test's
    was = os.environ.get('PYTEST_DEBUG_TEMPROOT')
    os.environ['PYTEST_DEBUG_TEMPROOT'] = root
    config._fr3d_temp = (root, _point(root), was)


def pytest_unconfigure(config):
    held = config.__dict__.pop('_fr3d_temp', None)
    if held:
        held[1]()
        if held[2] is None:
            os.environ.pop('PYTEST_DEBUG_TEMPROOT', None)
        else:
            os.environ['PYTEST_DEBUG_TEMPROOT'] = held[2]
        shutil.rmtree(held[0], ignore_errors=True)


@pytest.fixture(autouse=True)
def _temp_of_its_own():
    folder = tempfile.mkdtemp(prefix='t')
    back = _point(folder)
    yield
    back()
    shutil.rmtree(folder, ignore_errors=True)
