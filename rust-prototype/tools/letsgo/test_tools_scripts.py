"""Every tools/test_*.py, run as a script (`python tools/test_X.py`; the script-style ones hold no pytest tests, so pytest alone
collects nothing from them): each must exit 0. Rides the importer's pytest suite (`python -m pytest -q -p no:cacheprovider tools/letsgo`).
test_script_coverage.py has its own file here (test_script_coverage_gate.py), so it is left out."""
import subprocess
import sys
from pathlib import Path

import pytest

TOOLS = Path(__file__).resolve().parents[1]
FILES = sorted(p.name for p in TOOLS.glob('test_*.py') if p.name != 'test_script_coverage.py')


@pytest.mark.parametrize('name', FILES)
def test_the_tools_own_test_passes(name):
    r = subprocess.run([sys.executable, str(TOOLS / name)], capture_output=True, text=True, cwd=str(TOOLS.parent), timeout=900)
    assert r.returncode == 0, f'{name} exit {r.returncode}\n{(r.stdout + r.stderr)[-1500:]}'
    if r.stdout.startswith('SKIP '):      # (a script that lacks what it reads says why and ends well)
        pytest.skip(r.stdout.splitlines()[0][5:])
