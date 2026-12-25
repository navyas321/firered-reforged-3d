"""What the reading made (every zone, the index and the lights) and, apart from it, what FireRed's layers and the added places made of it, kept
between runs beside the standing world, so that a run of named places does not read and lay the whole world again. A tool's speed-up: off unless FR3D_WORLD_READ_CACHE names a folder (tools/world_run.py does).

It holds as long as everything those steps used is as it was: the modules of this folder they imported, every file and folder listing they read
here or in FireRed's data, where Let's Go's files are and, for what was made of an earlier keeping (`after`), that keeping: a change to a layer
rule makes the layers again and not the reading; a change to the reader makes both."""
import hashlib
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FOLDERS, FILES = ('zones', 'layers'), ('index.json', 'lights.json')
_opened = None      # {(listed, path)} while a watch is on
_hooked = False


def _hook(event, args):
    if _opened is None or event not in ('open', 'os.listdir', 'os.scandir') or not args or not isinstance(args[0], str):
        return
    if event == 'open' and isinstance(args[1], str) and set(args[1]) & set('wax+'):
        return
    _opened.add((event != 'open', os.path.abspath(args[0])))


def watch():
    """Notes what is read from now on, until `keep`."""
    global _opened, _hooked
    if not _hooked:
        sys.addaudithook(_hook)
        _hooked = True
    _opened = set()


def _passing(name):
    return name == '__pycache__' or name.startswith('test_') or name == 'conftest.py' or name.endswith('.pyc')


def _digest(path, listed):
    if listed:
        if not os.path.isdir(path):
            return 'gone'
        return hashlib.sha1('\n'.join(sorted(n for n in os.listdir(path) if not _passing(n))).encode()).hexdigest()
    if not os.path.isfile(path):
        return 'gone'
    with open(path, 'rb') as f:
        return hashlib.sha1(f.read()).hexdigest()


def _mark(after):
    return _digest(os.path.join(after, 'manifest.json'), False) if after else None


def keep(cache, world, data, romfs, after=None):
    """Ends the watch and keeps what the reading steps made in `world` under `cache`."""
    global _opened
    seen, _opened = set(_opened or ()), None
    seen |= {(False, os.path.abspath(f)) for f in (getattr(m, '__file__', None) for m in list(sys.modules.values())) if f}
    roots = {'tool': HERE, 'data': os.path.abspath(data)}
    inputs = []
    for listed, path in sorted(seen):
        for root, folder in roots.items():
            if path == folder or path.startswith(folder + os.sep):
                rel = os.path.relpath(path, folder)
                if not any(_passing(part) for part in rel.split(os.sep)):
                    inputs.append([root, rel.replace(os.sep, '/'), listed, _digest(path, listed)])
    # written beside and given its name when whole: another run's keeping or taking never finds half of one (tools/world_run.py side by side)
    new, old = '%s.%d.new' % (cache, os.getpid()), '%s.%d.old' % (cache, os.getpid())
    try:
        shutil.rmtree(new, ignore_errors=True)
        os.makedirs(new)
        for name in FOLDERS:
            if os.path.isdir(os.path.join(world, name)):
                shutil.copytree(os.path.join(world, name), os.path.join(new, name))
        for name in FILES:
            if os.path.isfile(os.path.join(world, name)):
                shutil.copy2(os.path.join(world, name), os.path.join(new, name))
        with open(os.path.join(new, 'manifest.json'), 'w', encoding='utf-8') as f:
            json.dump(dict(romfs=romfs, inputs=inputs, after=_mark(after)), f)
        if os.path.isdir(cache):
            os.rename(cache, old)
        os.rename(new, cache)
    except OSError:      # nothing kept is no fault: the next run reads for itself
        pass
    shutil.rmtree(new, ignore_errors=True)
    shutil.rmtree(old, ignore_errors=True)


def _stale(cache, data, romfs):
    """None where the keeping `cache` holds still; else what changed ('' where there is none)."""
    try:
        with open(os.path.join(cache, 'manifest.json'), encoding='utf-8') as f:
            manifest = json.load(f)
    except (OSError, ValueError):
        return ''
    if manifest['romfs'] != romfs:
        return "Let's Go's folder"
    roots = {'tool': HERE, 'data': os.path.abspath(data)}
    return next((rel for root, rel, listed, digest in manifest['inputs'] if _digest(os.path.join(roots[root], rel), listed) != digest), None)


def take(cache, world, data, romfs, say=print, after=None, what='the reading'):
    """Lays what was kept into `world` where all it was made from is as it was (and the keeping `after` it was made of holds too, and is the
    same one); False, with the first difference said, where not."""
    changed = _stale(cache, data, romfs)
    if changed is None and after:
        changed = _stale(after, data, romfs)
        if changed is None:
            with open(os.path.join(cache, 'manifest.json'), encoding='utf-8') as f:
                if json.load(f).get('after') != _mark(after):
                    changed = 'the reading under it'
    if changed is not None:
        if changed:
            say('world: %s is made again: %s changed since it was kept' % (what, changed))
        return False
    shutil.rmtree(os.path.join(world, 'layers'), ignore_errors=True)
    try:
        for name in FOLDERS:
            if os.path.isdir(os.path.join(cache, name)):
                shutil.copytree(os.path.join(cache, name), os.path.join(world, name), dirs_exist_ok=True)
        for name in FILES:
            if os.path.isfile(os.path.join(cache, name)):
                shutil.copy2(os.path.join(cache, name), os.path.join(world, name))
    except (OSError, shutil.Error):      # swapped away meanwhile: made again
        return False
    say('world: %s is taken as it was: nothing it was made from changed' % what)
    return True
