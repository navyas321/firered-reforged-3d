"""The world's tests import their neighbours from wherever pytest is run; temp folders go when they end (../temp_folders.py)."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
from temp_folders import _temp_of_its_own, pytest_configure, pytest_unconfigure  # noqa: E402,F401
