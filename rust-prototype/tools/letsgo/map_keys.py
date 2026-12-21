"""STUB (tests first)."""
HERE = '.'
FILE = 'maps.keys.json'
GLOBAL_DATA = ()


class Uncomputable(Exception):
    pass


class Trace:
    def __init__(self, folder=HERE):
        raise NotImplementedError


def traced(mid, make, folder=HERE, sink=None):
    raise NotImplementedError


def function_digest(refs, folder=HERE):
    raise NotImplementedError


def map_key(sources, refs, folder=HERE, global_digest=''):
    raise NotImplementedError


def entry(sources, refs, folder=HERE, global_digest=''):
    raise NotImplementedError


def load(out):
    raise NotImplementedError


def save(out, entries):
    raise NotImplementedError


def plan(old, now, folder=HERE, global_digest='', forced=(), floor=True):
    raise NotImplementedError
