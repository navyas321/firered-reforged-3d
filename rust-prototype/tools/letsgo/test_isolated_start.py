"""An importer started as Setup's own Python starts it (isolated: the script's folder is not on the path by itself) finds its own modules. 12-21: `import glb_stage` stood above the
line that puts the script's folder on the path, so import_letsgo_field.py ended at once under `python -I`; the suite did not see it, because pytest puts the folder on the path."""
import glob
import os
import subprocess
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
IMPORTERS = sorted(os.path.basename(p) for p in glob.glob(os.path.join(HERE, 'import_letsgo_*.py')))


@pytest.mark.parametrize('script', IMPORTERS)
def test_an_importer_finds_its_modules_when_it_is_started_isolated(script, tmp_path):
    code = "import runpy, sys; sys.argv = ['x']; runpy.run_path(%r, run_name='not_main')" % os.path.join(HERE, script)
    got = subprocess.run([sys.executable, '-I', '-c', code], cwd=str(tmp_path), capture_output=True, text=True, timeout=120)
    assert got.returncode == 0, got.stderr[-600:]
