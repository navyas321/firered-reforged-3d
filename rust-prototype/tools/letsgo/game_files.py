"""Where the files a test of the real game reads stand: from the environment alone. No file of this repository names a folder of
anyone's PC."""
import os


def named(variable):
    """What the environment variable `variable` names; where it is not set, a path that is never there, so that the test that
    asks skips with its own reason."""
    return os.environ.get(variable) or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'not-set', variable)
