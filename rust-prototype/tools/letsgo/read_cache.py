"""What the reading made (every zone, the index and the lights), kept between runs beside the standing world, so that a run of named places does
not read the whole world again. A tool's speed-up: off unless FR3D_WORLD_READ_CACHE names a folder (tools/world_run.py does).

A keeping holds as long as what the reading is made of is as it was: the modules its entry point imports, function by function (and no test, no
file nothing imports, no untracked helper beside them), every file and every listing of rows it read here or in FireRed's data, and where Let's
Go's files are. One keeping for each such key (read-<its digest>), the newest three: seats' trees differ, and each found its own thrown out.
This file is in no key; FORM counts the keeping's form instead. Every run says how many zones it took and how many it made again, and why."""
import ast
import hashlib
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FOLDERS, FILES = ('zones',), ('index.json', 'lights.json')
QUEUE = ('par.py',)      # the run's queue and its memory figures: it changes no made file, so it is in no key
FORM, KEEPINGS = 2, 3      # the form of a keeping: raised when what is kept or how changes
_opened = None      # {(listed, path)} while a watch is on
_before = set()      # the modules loaded when the watch began
_hooked = False


def _hook(event, args):
    if _opened is None or event not in ('open', 'os.listdir', 'os.scandir') or not args or not isinstance(args[0], str):
        return
    if event == 'open' and isinstance(args[1], str) and set(args[1]) & set('wax+'):
        return
    _opened.add((event != 'open', os.path.abspath(args[0])))


def watch():
    """Notes what is read from now on, until `keep`."""
    global _opened, _hooked, _before
    _before = set(sys.modules)
    if not _hooked:
        sys.addaudithook(_hook)
        _hooked = True
    _opened = set()


def _passing(name):
    return name == '__pycache__' or name.startswith('test_') or name == 'conftest.py' or name.endswith('.pyc')


# The reading's entry point: what it imports, however deep, is what it is made of (nothing else under this folder is).
READ = ('world/read.py', 'world/plates.py')
_why = {}      # the keepings' folder -> why none was taken


def _module(name, near):
    """The files of the module `name` under this folder, its packages' first, looked for in `near` and then where the importer looks."""
    for top in (near, HERE, os.path.join(HERE, 'layers'), os.path.join(HERE, 'world')):
        parts, found = name.split('.'), []
        for n, part in enumerate(parts):
            here = os.path.join(top, *parts[:n + 1])
            if os.path.isfile(os.path.join(here, '__init__.py')):
                found.append(os.path.join(here, '__init__.py'))
            elif os.path.isfile(here + '.py'):
                found.append(here + '.py')
            elif not os.path.isdir(here):
                break
        else:
            return found
    return []


def _closure(roots):
    """Every file under this folder that `roots` import, at the top or inside a function, and theirs."""
    seen, todo = set(), [os.path.join(HERE, *r.split('/')) for r in roots]
    while todo:
        path = os.path.abspath(todo.pop())
        if path in seen or not os.path.isfile(path) or os.path.basename(path) in QUEUE:
            continue
        seen.add(path)
        with open(path, 'rb') as f:
            tree = ast.parse(f.read())
        for node in ast.walk(tree):
            names, near = [], os.path.dirname(path)
            if isinstance(node, ast.Import):
                names = [a.name for a in node.names]
            elif isinstance(node, ast.ImportFrom):
                for _ in range(node.level - 1):
                    near = os.path.dirname(near)
                base = node.module or ''
                names = ([base] if base else []) + ['.'.join(filter(None, (base, a.name))) for a in node.names]
            for name in names:
                todo += _module(name, near)
    return seen


def _digest(path, listed):
    if listed:
        if not os.path.isdir(path):
            return 'gone'
        # (a listing names the rows a step reads; a module counts by being imported, so no .py name does)
        return hashlib.sha1('\n'.join(sorted(n for n in os.listdir(path) if not (_passing(n) or n.endswith('.py')))).encode()).hexdigest()
    if not os.path.isfile(path):
        return 'gone'
    with open(path, 'rb') as f:
        return hashlib.sha1(f.read()).hexdigest()


def keep(cache, world, data, romfs, roots=READ, say=None):
    """Ends the watch and keeps what the reading made in `world` under `cache`, in the folder of its own key."""
    global _opened
    before = _before
    seen, _opened = set(_opened or ()), None
    # read as data: what is no module; a module counts by the reading's imports, and by being loaded for the first time while it ran (by name)
    seen = {(listed, path) for listed, path in seen if not path.endswith('.py') and not (listed and path in [os.path.abspath(p) for p in sys.path])}
    seen |= {(False, path) for path in _closure(roots)}
    seen |= {(False, os.path.abspath(f)) for f in (getattr(m, '__file__', None) for n, m in list(sys.modules.items()) if n not in before) if f}
    if say:
        there = os.path.join(world, 'zones')
        say('world: cache: the reading: used 0 zones, made again %d zones: %s' % (len(os.listdir(there)) if os.path.isdir(there) else 0,
                                                                                _why.pop(cache, 'a run of the whole world makes its own')))
    folders = {'tool': HERE, 'data': os.path.abspath(data)}
    inputs = []
    for listed, path in sorted(seen):
        for root, folder in folders.items():
            if path == folder or path.startswith(folder + os.sep):
                rel = os.path.relpath(path, folder).replace(os.sep, '/')
                if not any(_passing(part) for part in rel.split('/')) and rel not in ('read_cache.py',) + QUEUE:
                    inputs.append([root, rel, listed, _digest(path, listed)])
    there = os.path.join(cache, 'read-' + hashlib.sha1(json.dumps([romfs, inputs]).encode()).hexdigest()[:12])
    # written beside and given its name when whole: another run's keeping or taking never finds half of one (tools/world_run.py side by side)
    new, old = '%s.%d.new' % (there, os.getpid()), '%s.%d.old' % (there, os.getpid())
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
            json.dump(dict(form=FORM, romfs=romfs, inputs=inputs), f)
        if os.path.isdir(there):
            os.rename(there, old)
        os.rename(new, there)
        for spare in _keepings(cache)[KEEPINGS:]:
            shutil.rmtree(spare, ignore_errors=True)
    except OSError:      # nothing kept is no fault: the next run reads for itself
        pass
    shutil.rmtree(new, ignore_errors=True)
    shutil.rmtree(old, ignore_errors=True)


def _keepings(cache):
    """The whole keepings under `cache`, the one last made or taken first."""
    found = []
    for name in os.listdir(cache) if os.path.isdir(cache) else []:
        if name.startswith('read-') and '.' not in name:
            try:
                found.append((os.path.getmtime(os.path.join(cache, name, 'manifest.json')), os.path.join(cache, name)))
            except OSError:
                pass
    return [path for _, path in sorted(found, reverse=True)]


def _stale(keeping, data, romfs):
    """None where `keeping` holds still; else what changed ('' where it cannot be read)."""
    try:
        with open(os.path.join(keeping, 'manifest.json'), encoding='utf-8') as f:
            manifest = json.load(f)
    except (OSError, ValueError):
        return ''
    if manifest.get('form') != FORM:
        return 'the form of a keeping'
    if manifest['romfs'] != romfs:
        return "Let's Go's folder"
    folders = {'tool': HERE, 'data': os.path.abspath(data)}
    return next((rel for root, rel, listed, digest in manifest['inputs'] if _digest(os.path.join(folders[root], rel), listed) != digest), None)


def take(cache, world, data, romfs, say=print):
    """Lays into `world` a kept reading that was made of what is here now; False where none is, with the first difference of the newest one
    noted for keep() to say."""
    why = ''
    for n, keeping in enumerate(_keepings(cache)):
        changed = _stale(keeping, data, romfs)
        if changed is not None:
            why = why if n else changed
            continue
        try:
            for name in FOLDERS:
                if os.path.isdir(os.path.join(keeping, name)):
                    shutil.copytree(os.path.join(keeping, name), os.path.join(world, name), dirs_exist_ok=True)
            for name in FILES:
                if os.path.isfile(os.path.join(keeping, name)):
                    shutil.copy2(os.path.join(keeping, name), os.path.join(world, name))
            os.utime(os.path.join(keeping, 'manifest.json'))
        except (OSError, shutil.Error):      # swapped away meanwhile
            continue
        there = os.path.join(world, 'zones')
        say('world: cache: the reading: used %d zones, made again 0' % (len(os.listdir(there)) if os.path.isdir(there) else 0))
        return True
    _why[cache] = why + ' changed' if why else 'nothing was kept'
    return False
