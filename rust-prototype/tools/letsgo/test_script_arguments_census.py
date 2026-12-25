"""The argument census of every script a map can reach (tools/script_arguments_census.py): any finding fails. It runs in the importer's
pytest suite (`python -m pytest -q -p no:cacheprovider tools/letsgo`), so no fixer has a step to remember."""
import os
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import script_arguments_census as census  # noqa: E402


@pytest.fixture(scope='module')
def found():
    if not os.path.isdir(os.path.join(census.ROOT, 'reference', 'pokefirered')):
        pytest.skip('no FireRed reference folder (reference/pokefirered) in this tree')
    return census.census()


@pytest.mark.parametrize('kind', ['trainer mode', 'step callback', 'variable', 'flag', 'item', 'species', 'trainer', 'text',
                                  'off-map object', 'std string'])
def test_nothing_a_reachable_script_uses_is_unsupported(found, kind):
    assert found[kind] == {}, f'{kind}: a script a map reaches uses something the runner cannot do: {found[kind]}'
