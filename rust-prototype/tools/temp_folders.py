"""temp-leftovers (12-21): one place for the tests' temp folders. The run has a folder of its own in Temp, each test one inside it, and tempfile.tempdir with
TMPDIR / TEMP / TMP point there, so the folders a test, the code it calls or a process it starts make (tempfile.mkdtemp) go when the test ends; what a module or
a setUpClass made goes when the run ends. Loaded by the conftest.py beside the tests."""
import os
import shutil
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


def pytest_configure(config):
    if hasattr(config, '_fr3d_temp'):
        return
    root = tempfile.mkdtemp(prefix='fr3d-tests-')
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
