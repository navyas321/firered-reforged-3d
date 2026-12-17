"""A cache of the import's results that are a pure function of the game's files and the importer's code, kept OUTSIDE the made assets.

Used only when FR3D_LETSGO_CACHE names a folder (the developers' trial imports set it). Setup does not set it: a player's first install (and every
later one) runs exactly as before, with no cache read and none written. Each entry is named by a key, the sha256 of everything its result reads:
the importer's code, the game's model files (name, size and time of each file of the field archive, and the zone names file), and the entry's own
inputs. A changed key is another name: it recomputes, never reuses. An entry is written whole (a temporary name, then renamed).
"""
import hashlib
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__))
ENV = 'FR3D_LETSGO_CACHE'
ZONE_NAMES = os.path.join('bin', 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl')


def folder():
    """The cache folder, or None: no cache (Setup, and every run that does not ask for one)."""
    path = os.environ.get(ENV)
    if not path:
        return None
    os.makedirs(path, exist_ok=True)
    return path


def code_digest():
    """sha256 of the importer's own code: every non-test .py of this folder and of the released importer's folder (name and bytes)."""
    h = hashlib.sha256()
    for d in (HERE, os.path.join(HERE, '..', 'letsgo_released')):
        for name in sorted(os.listdir(d)):
            if name.endswith('.py') and not name.startswith('test_'):
                h.update(('code:%s/%s\n' % (os.path.basename(os.path.abspath(d)), name)).encode())
                with open(os.path.join(d, name), 'rb') as f:
                    h.update(f.read())
    return h.hexdigest()


def romfs_identity(romfs):
    """sha256 of the game's model files as listed: each file of bin/archive/field (name, size, modified time) and the zone names file."""
    h = hashlib.sha256()
    field = os.path.join(romfs, 'bin', 'archive', 'field')
    for name in sorted(os.listdir(field)):
        st = os.stat(os.path.join(field, name))
        h.update(('field:%s:%d:%d\n' % (name, st.st_size, st.st_mtime_ns)).encode())
    z = os.path.join(romfs, ZONE_NAMES)
    if os.path.exists(z):
        st = os.stat(z)
        h.update(('zones:%d:%d\n' % (st.st_size, st.st_mtime_ns)).encode())
    return h.hexdigest()


def key(*parts):
    h = hashlib.sha256()
    for p in parts:
        h.update(repr(p).encode() + b'\n')
    return h.hexdigest()[:40]


def entry_path(cache, name, k):
    return os.path.join(cache, '%s-%s' % (name, k))


def put_file(cache, name, k, src):
    """Stores the file `src` as entry `name`, key `k` (written whole)."""
    dst = entry_path(cache, name, k)
    tmp = dst + '.part%d' % os.getpid()
    shutil.copyfile(src, tmp)
    os.replace(tmp, dst)


def get_file(cache, name, k, dst):
    """Copies the entry to `dst` and returns True; False when there is none under this key."""
    src = entry_path(cache, name, k)
    if not os.path.isfile(src):
        return False
    shutil.copyfile(src, dst)
    return True
