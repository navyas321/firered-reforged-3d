"""temp-leftovers (12-21): the tests and the code they call make temp folders (tempfile.mkdtemp) that nothing removed; 14,058 lay in Temp. conftest.py gives each test
a folder of its own that goes when it ends. These two run in this order."""
import os
import subprocess
import sys
import tempfile

_MADE = []


def test_1_what_a_test_makes_lies_in_a_folder_of_its_own():
    made = tempfile.mkdtemp()
    child = subprocess.run([sys.executable, '-c', 'import tempfile; print(tempfile.mkdtemp())'], capture_output=True, text=True, check=True).stdout.strip()
    open(os.path.join(made, 's.glb'), 'wb').close()
    home = os.path.basename(os.path.dirname(made))
    assert home.startswith('t') and os.path.basename(os.path.dirname(os.path.dirname(made))).startswith('fr3d-tests-'), made
    assert os.path.dirname(child) == os.path.dirname(made), 'a process the test starts makes its folders there too: ' + child
    _MADE.extend([made, child])


def test_2_and_they_are_gone_when_it_has_ended():
    assert _MADE, 'run after test_1'
    assert [p for p in _MADE if os.path.exists(p)] == []


def test_3_pytests_own_tmp_path(tmp_path):
    (tmp_path / 's.glb').write_bytes(b'')


def test_4_still_works_in_the_next_test(tmp_path):
    """pytest makes its own temp root the first time a test asks for tmp_path: it must not lie in that test's folder."""
    assert tmp_path.is_dir()
