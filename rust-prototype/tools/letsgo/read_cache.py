"""What the reading made (every zone, the index and the lights) and, apart from it, what FireRed's layers and the added places made of it, kept
between runs beside the standing world, so that a run of named places does not read and lay the whole world again. A tool's speed-up: off unless FR3D_WORLD_READ_CACHE names a folder (tools/world_run.py does).

It holds as long as what those steps are made of is as it was: the modules their entry points import, function by function (and no test, no
file nothing imports, no untracked helper beside them), every file and every listing of rows they read here or in FireRed's data, where Let's
Go's files are and, for what was made of an earlier keeping (`after`), that keeping: a change to a layer rule makes the layers again and not
the reading; a change to the reader makes both. Every run says, for each of the two, how many zones it took and how many it made again, and why."""
import ast
import hashlib
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FOLDERS, FILES = ('zones', 'layers'), ('index.json', 'lights.json')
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


# The entry points of the two steps: what they import, however deep, is what each is made of (nothing else under this folder is).
READ = ('read_cache.py', 'world/read.py')
LAID = ('read_cache.py', 'layers/lay.py', 'layers/alias.py', 'layers/wall_kinds.py', 'layers/added/copy.py', 'layers/added/make.py',
        'world/added_cells.py', 'world/skirt.py', 'arenas.py')
# the reader asks these only where a thing of theirs stands (`placed`): what their makers import inside a function is not the reading's
PLACERS = ('world/made_cameras.py', 'world/made_effects.py', 'world/made_fog.py', 'world/made_sounds.py')
_why = {}      # the keeping's folder -> why it was not taken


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


def _closure(roots, shallow=()):
    """Every file under this folder that `roots` import, at the top or inside a function, and theirs; of the files `shallow` names, what they
    import at the top alone."""
    seen, todo = set(), [os.path.join(HERE, *r.split('/')) for r in roots]
    while todo:
        path = os.path.abspath(todo.pop())
        if path in seen or not os.path.isfile(path):
            continue
        seen.add(path)
        with open(path, 'rb') as f:
            tree = ast.parse(f.read())
        only_top = os.path.relpath(path, HERE).replace(os.sep, '/') in shallow
        for node in (tree.body if only_top else ast.walk(tree)):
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


def _mark(after):
    return _digest(os.path.join(after, 'manifest.json'), False) if after else None


def keep(cache, world, data, romfs, after=None, roots=(), say=None, what='', places=None):
    """Ends the watch and keeps what the reading steps made in `world` under `cache`; `roots`: the step's entry points (READ, LAID)."""
    global _opened
    before = _before
    seen, _opened = set(_opened or ()), None
    # read as data: what is no module; a module counts by the step's imports, and by being loaded for the first time while it ran (by name)
    seen = {(listed, path) for listed, path in seen if not path.endswith('.py') and not (listed and path in [os.path.abspath(p) for p in sys.path])}
    seen |= {(False, path) for path in _closure(roots, PLACERS if roots == READ else ())}
    seen |= {(False, os.path.abspath(f)) for f in (getattr(m, '__file__', None) for n, m in list(sys.modules.items()) if n not in before) if f}
    if say:
        there = os.path.join(world, 'zones')
        say('world: cache: %s: used 0 zones, made again %d zones: %s' % (what, len(os.listdir(there)) if os.path.isdir(there) else 0,
                                                                         _why.pop(cache, 'a run of the whole world makes its own')))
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
            json.dump(dict(romfs=romfs, inputs=inputs, after=_mark(after), places=places), f)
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


def take(cache, world, data, romfs, say=print, after=None, what='the reading', places=None):
    """Lays what was kept into `world` where all it was made from is as it was (and the keeping `after` it was made of holds too, and is the
    same one); False, with the first difference said, where not."""
    changed = _stale(cache, data, romfs)
    if changed is None and after:
        changed = _stale(after, data, romfs)
        if changed is None:
            with open(os.path.join(cache, 'manifest.json'), encoding='utf-8') as f:
                if json.load(f).get('after') != _mark(after):
                    changed = 'the reading under it'
    if changed is None:
        with open(os.path.join(cache, 'manifest.json'), encoding='utf-8') as f:
            held = json.load(f).get('places')      # None: every place's
        if held is not None and (places is None or not set(places) <= set(held)):
            _why[cache] = 'it was laid for other places'
            return False
    if changed is not None:
        _why[cache] = changed + ' changed' if changed else 'nothing was kept'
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
    there = os.path.join(world, 'zones')
    say('world: cache: %s: used %d zones, made again 0' % (what, len(os.listdir(there)) if os.path.isdir(there) else 0))
    return True
