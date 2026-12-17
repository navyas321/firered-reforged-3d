"""The coverage gate (tools/test_script_coverage.py: every command, special and movement action a script of any map reaches is built or listed)
in the importer's pytest suite, where the fixers already run it (`python -m pytest -q -p no:cacheprovider tools/letsgo`). It was not run
anywhere, so it stood red on the line from #1193 until the census found it."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from test_script_coverage import Coverage  # noqa: E402,F401  (pytest collects the imported TestCase)
