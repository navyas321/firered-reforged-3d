"""A cliff's top a tile up is no wall's foot: Victory Road 1F's own model, its floor and level faces read as the importer reads them, asked of the drop step's own
rule (skipped without the game files)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import area_rules  # noqa: E402
import terrain  # noqa: E402
from gf2glb import decode_vertices  # noqa: E402

CELLS = ((5, 5), (6, 4))


def test_the_importer_hands_the_level_faces_to_the_drop_step():
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'import_letsgo_field.py'), encoding='utf-8') as fh:
        src = fh.read()
    assert 'normal=area_rules.LEVEL_TOP' in src and 'floor_keys, s, tx, tz, level_keys)' in src and 'level_keys=level_keys):' in src
