"""One read and one write per scene file for a run of edits (border-pass-silent).

The border pass (import_letsgo_field.over_neighbour_pass) cuts a map's files once per neighbour; each cut read the whole file and wrote it back.
Inside `staging()` every read of a scene file (harbour_rules._read, standing_glb.Glb, world_fit.glb_triangles) is served from the bytes held here
once the file has been written, and a write is held; leaving the block writes each file that was changed, once, with the bytes of its last write.
The bytes are the ones the separate writes would have left. A block that ends in an error writes nothing."""
import contextlib
import os
import time

_held = None


def key(path):
    return os.path.abspath(path)


def staged(path):
    """Whether the file has been written inside the open block (a reader must not use a copy of the file's older bytes)."""
    return _held is not None and key(path) in _held


def read(path):
    if _held is not None and key(path) in _held:
        return _held[key(path)]
    with open(path, 'rb') as f:
        return f.read()


def again(act, *args, tries=8):
    """`act(*args)`, tried again with a short wait while Windows says PermissionError: a virus scanner or an indexer holds a file just written or about to be replaced
    for a moment (a map run stopped on it, WinError 32). A file that stays held raises after some 3 s."""
    for n in range(tries):
        try:
            return act(*args)
        except PermissionError:
            if n + 1 == tries:
                raise
            time.sleep(0.1 * (n + 1))


def put(path, data):
    """Write a file as a NEW file put in the old one's place (a `.part` file, then os.replace): a hard link to the old file (stopped.Guard's copy of it
    to put back) keeps the old bytes. Never `open(path, 'wb')` on a scene file a guarded step may write."""
    with open(path + '.part', 'wb') as f:
        f.write(data)
    again(os.replace, path + '.part', path)


def write(path, data):
    if _held is not None:
        _held[key(path)] = bytes(data)
        return
    put(path, data)


@contextlib.contextmanager
def staging():
    global _held
    if _held is not None:
        yield          # nested: the outer block flushes
        return
    _held = {}
    try:
        yield
        held = _held
    finally:
        _held = None
    for path, data in held.items():
        put(path, data)
