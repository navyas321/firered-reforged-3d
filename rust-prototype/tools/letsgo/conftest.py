"""The tests' temp folders go when they end (temp_folders.py)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from temp_folders import _temp_of_its_own, pytest_configure, pytest_unconfigure  # noqa: E402,F401
