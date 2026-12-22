"""A crevice filled inside a walked cell moves no cliff piece with it: Victory Road 1F's own cells through the importer's straightening step (skipped without the map
data)."""
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import register_areas  # noqa: E402
import terrain  # noqa: E402

RES = 4
CELL = (16, 8)
