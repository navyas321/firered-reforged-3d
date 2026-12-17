"""A cache of the import's results that are a pure function of the game's files and the importer's code, kept OUTSIDE the made assets.

Used only when FR3D_LETSGO_CACHE names a folder (the developers' trial imports set it). Setup does not set it: a player's first install (and every
later one) runs exactly as before, with no cache read and none written. Each entry is named by a key, the sha256 of everything its result reads:
the importer's code, the game's model files (name, size and time of each file of the field archive, and the zone names file), and the entry's own
inputs. A changed key is another name: it recomputes, never reuses. An entry is written whole (a temporary name, then renamed).
"""
import hashlib
import json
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


class HashMemory:
    """The sha256 of files, remembered by (path, size, modified time) in the cache folder: a file whose size and time are those it had when it was
    hashed is not read again, so a manifest's rehash reads only the files that changed. The hash returned is always the file's own: a file of
    another size or time is read and its new hash remembered."""

    def __init__(self, cache):
        self.path = os.path.join(cache, 'file-hashes.json')
        self.seen = {}
        if os.path.exists(self.path):
            with open(self.path, encoding='utf-8') as f:
                self.seen = json.load(f)
        self.dirty = False

    def sha256(self, path):
        st = os.stat(path)
        k = os.path.abspath(path)
        mine = self.seen.get(k)
        if mine and mine[0] == st.st_size and mine[1] == st.st_mtime_ns:
            return mine[2]
        h = hashlib.sha256()
        with open(path, 'rb') as f:
            for chunk in iter(lambda: f.read(1 << 20), b''):
                h.update(chunk)
        self.seen[k] = [st.st_size, st.st_mtime_ns, h.hexdigest()]
        self.dirty = True
        return h.hexdigest()

    def save(self):
        if not self.dirty:
            return
        tmp = self.path + '.part%d' % os.getpid()
        with open(tmp, 'w', encoding='utf-8') as f:
            json.dump(self.seen, f)
        os.replace(tmp, self.path)
        self.dirty = False


class ReadSignatures:
    """What a reader read of a map's height file, kept by (the sha256 of that file as the folder holds it after the wet rules, the reader): the
    view of it the reader's import took BEFORE the wet rules raised cells (the file in the folder is the raised one, which no reader read). A later
    run compares the view of the map made again with the one recorded for the file it replaces: the same view, and the reader is kept. A file with
    no record (the first run, or any folder a run with a cache did not leave) has none, and its readers are made again, as without a cache."""

    def __init__(self, cache):
        self.path = os.path.join(cache, 'read-signatures.json')
        self.seen = {}
        if os.path.exists(self.path):
            with open(self.path, encoding='utf-8') as f:
                self.seen = json.load(f)

    @staticmethod
    def name(file_sha, reader):
        return '%s|%s' % (file_sha, reader)

    def get(self, file_sha, reader):
        return self.seen.get(self.name(file_sha, reader))

    def put(self, file_sha, reader, signature):
        self.seen[self.name(file_sha, reader)] = signature

    def save(self):
        tmp = self.path + '.part%d' % os.getpid()
        with open(tmp, 'w', encoding='utf-8') as f:
            json.dump(self.seen, f)
        os.replace(tmp, self.path)
