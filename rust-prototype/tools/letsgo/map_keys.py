"""A key for each map's made files, kept beside them (maps.keys.json): Setup remakes a map only when its key changed (SETUP-MAP-CACHE).

A map's key is the sha256 of what its make read:
  - its own sources (`sources`: the Let's Go rows, FireRed's layout and the map's row, as the importer holds them, given as one text),
  - the source of every importer function that RAN while the map was made (`Trace`: recorded in the map's own process, kept in the entry as `refs`),
  - the global inputs no rule is named for (`global_digest`: the data files of this folder named in GLOBAL_DATA, the kit and door table the map is drawn
    with, the game's model files, and the version below).
What the map reads of its neighbours is not in the key: an update's readers are made again by the importer's Cascade, when what they read changed.
A new rule that starts to apply to a map ran in no earlier make, so no entry lists it: the recipe rows that name the map stay a floor (`plan`).
A key that cannot be computed means the map is made again (`Uncomputable`, a function or module gone): the plan fails toward making, never toward keeping.
"""
import glb_stage
import hashlib
import json
import os
import sys

import step_reach

HERE = os.path.dirname(os.path.abspath(__file__))
FILE = 'maps.keys.json'
VERSION = 1      # the keys file format: a file of another version means every covered map is made again (`format_changed`); it is NOT the way to say a rule the trace cannot see changed (that moves the global digest: add it to OUTSIDE_ROOTS)
# The data files of this folder a map's make reads: a change in one moves every map. Test: test_map_keys.test_every_data_file_a_map_make_can_open_is_named.
GLOBAL_DATA = ('cave_ladders_left.json', 'field-footprints.json', 'ground_pictures.json', 'letsgo_kinds.json', 'letsgo_roots.json', 'room_rules.json')
# The data files a map reads only its own part of (its `sources` hold that part).
PER_MAP_DATA = ('world.json',)
# The work done outside the trace (BUG map-cache review F2): the door pictures and the helper process of the crown search are part of a map's make, the
# passes over the made files (water, borders, walls) run after it. passes-own-key: each has a digest of its own. A changed MAKE key makes the map
# again; a changed PASS digest runs the passes again over the files kept from before them (goes_on.put_before).
OUTSIDE_ROOTS = (('import_letsgo_field', 'export_door_pictures'), ('import_letsgo_field', 'hand_over_doors'), ('gf2glb', '_search_and_keep'))
PASS_ROOTS = (('import_letsgo_field', 'water_then_walls'), ('import_letsgo_field', 'write_walls'), ('import_letsgo_field', 'in_whole_order'),
              ('import_letsgo_field', 'over_neighbour_pass'),
              # handed to the pool by name, which the walk over calls does not follow
              ('import_letsgo_field', 'wet_unit'), ('import_letsgo_field', 'walls_unit'), ('import_letsgo_field', 'border_unit'),
              ('import_letsgo_field', 'under_neighbour_unit'), ('late_bare', 'unit'), ('far_reach', 'unit'), ('wet_rules', 'apply'))
MAP_ROOT = ('import_letsgo_field', 'import_map')
RECORDED = {}      # map -> the refs of the functions that ran for it, in this process (`traced` with no sink)


class Uncomputable(Exception):
    """A key that cannot be told: the map is made again."""


def _ref_of(path, lineno, folder, cache):
    """('module', 'name' or 'Class.method') of the top-level function or method of `path` whose text holds `lineno`; None if there is none."""
    import ast
    if path not in cache:
        try:
            tree = ast.parse(open(path, 'rb').read())
        except (OSError, SyntaxError):
            cache[path] = []
            return None
        spans = []
        for n in tree.body:
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)):
                spans.append((n.lineno - len(n.decorator_list), n.end_lineno, n.name))
            elif isinstance(n, ast.ClassDef):
                for m in n.body:
                    if isinstance(m, (ast.FunctionDef, ast.AsyncFunctionDef)):
                        spans.append((m.lineno - len(m.decorator_list), m.end_lineno, '%s.%s' % (n.name, m.name)))
        cache[path] = spans
    for start, end, qual in cache[path]:
        if start <= lineno <= end:
            return (os.path.splitext(os.path.basename(path))[0], qual)
    return None


class Trace:
    """Records the functions of the importer's folder that are called while it is open: `refs`, as sorted 'module:qualified name' texts. One entry
    for each code object (Python 3.12's sys.monitoring disables the event after the first call, so the cost is one call each; before it, setprofile)."""

    def __init__(self, folder=HERE):
        self.folder = os.path.normcase(os.path.abspath(folder)) + os.sep
        self.codes = {}
        self.refs = []
        self._mon = hasattr(sys, 'monitoring')
        self._tool = None

    def _inside(self, code):
        return os.path.normcase(os.path.abspath(code.co_filename)).startswith(self.folder) and code.co_filename.endswith('.py')

    def __enter__(self):
        if self._mon:
            mon = sys.monitoring
            for tool in (3, 4, 2):      # a free id (0 is the debugger, 1 coverage, 5 the profiler's)
                if mon.get_tool(tool) is None:
                    self._tool = tool
                    break
            else:
                self._mon = False
        if self._mon:
            mon = sys.monitoring
            mon.use_tool_id(self._tool, 'map_keys')

            def start(code, offset):
                if self._inside(code):
                    self.codes[(code.co_filename, code.co_firstlineno)] = code
                return mon.DISABLE
            mon.register_callback(self._tool, mon.events.PY_START, start)
            mon.set_events(self._tool, mon.events.PY_START)
        else:
            def prof(frame, event, arg):
                if event == 'call':
                    code = frame.f_code
                    if (code.co_filename, code.co_firstlineno) not in self.codes and self._inside(code):
                        self.codes[(code.co_filename, code.co_firstlineno)] = code
            self._old = sys.getprofile()
            sys.setprofile(prof)
        return self

    def __exit__(self, *exc):
        if self._mon:
            mon = sys.monitoring
            mon.set_events(self._tool, 0)
            mon.register_callback(self._tool, mon.events.PY_START, None)
            mon.free_tool_id(self._tool)
            mon.restart_events()
        else:
            sys.setprofile(self._old)
        cache = {}
        found = set()
        for (path, line), code in self.codes.items():
            ref = _ref_of(path, line, self.folder, cache)
            if ref:
                found.add('%s:%s' % ref)
            elif not code.co_name.startswith('<'):      # a module's body and its module-level lambdas are in the global digest (constants); any other code the trace cannot name must not be dropped (S1)
                found.add(REACH_REF)
        self.refs = sorted(found)
        return False


def traced(mid, make, folder=HERE, sink=None):
    """`make()` under a Trace: what it returns. The functions that ran are appended to `sink` as one list when given, else kept in RECORDED[mid]."""
    if sink is None and not hasattr(sys, 'monitoring') and not os.environ.get('FR3D_MAP_KEYS'):
        return make()      # Python before 3.12 (a developer's trial import) has no cheap trace: the map gets the whole-reach key (finish_keys)
    t = Trace(folder)
    with t:
        result = make()
    if sink is not None:
        sink.append(t.refs)
    else:
        RECORDED[mid] = t.refs
    return result


REACH_REF = '*reach'      # a key made with no trace (the first update after keys begin): the refs are the whole reach of the make


def function_digest(refs, folder=HERE):
    """sha256 of the source of each ref ('module:name'), and of the constants of its module it mentions. Uncomputable when a module or function is gone."""
    names = []
    if REACH_REF in refs:
        try:
            return step_reach.digest([('import_letsgo_field', 'import_map')], folder)
        except Exception as e:
            raise Uncomputable('%s: %s' % (type(e).__name__, e))
    for r in refs:
        try:
            m, q = r.split(':', 1)
        except ValueError:
            raise Uncomputable(r)
        names.append((m, q))
    try:
        return step_reach.named_digest(names, folder)
    except Exception as e:      # a module or function that is gone, a file that no longer parses: not a key
        raise Uncomputable('%s: %s' % (type(e).__name__, e))


def global_digest(folder=HERE, romfs=None, out=None):
    """sha256 of the inputs no rule is named for: GLOBAL_DATA (a named file that is not there is Uncomputable), the constants and top-level statements of
    every module the make reaches (F1), the functions of the passes outside the trace and the door table's code (F2), the game's model files and the
    version. `out` is no longer read: the kit and door table are made from code and files this digest already holds."""
    h = hashlib.sha256(('v%d\n' % VERSION).encode())
    for n in GLOBAL_DATA:
        p = os.path.join(folder, n)
        if not os.path.exists(p):
            raise Uncomputable('the data file %s the key names is not in %s' % (n, folder))
        h.update(n.encode() + b'\n')
        h.update(open(p, 'rb').read())
    try:
        roots = [MAP_ROOT] + list(OUTSIDE_ROOTS)
        h.update(step_reach.constants_digest(roots, folder).encode())
        h.update(step_reach.named_digest(step_reach.call_path(list(OUTSIDE_ROOTS), folder), folder).encode())
        import import_cache
        h.update(import_cache.door_table_digest(folder).encode())
    except Uncomputable:
        raise
    except Exception as e:
        raise Uncomputable('%s: %s' % (type(e).__name__, e))
    h.update(('python %d.%d\n' % sys.version_info[:2]).encode())      # S5: the bundled Python and packages
    req = os.path.join(folder, '..', '..', '..', 'installer', 'requirements.txt')
    if os.path.exists(req):
        h.update(open(req, 'rb').read())
    if romfs:
        import import_cache
        h.update(import_cache.romfs_identity(romfs).encode())
    return h.hexdigest()


def pass_digest(folder=HERE):
    """sha256 of the passes over the made maps: their functions' text and the constants and top-level statements of the modules they reach."""
    h = hashlib.sha256(('v%d passes\n' % VERSION).encode())
    try:
        h.update(step_reach.constants_digest(list(PASS_ROOTS), folder).encode())
        h.update(step_reach.named_digest(step_reach.call_path(list(PASS_ROOTS), folder), folder).encode())
    except Exception as e:
        raise Uncomputable('%s: %s' % (type(e).__name__, e))
    return h.hexdigest()


def sha(text):
    return hashlib.sha256(str(text).encode()).hexdigest()[:40]


def combine(sources_sha, funcs_sha, global_digest=''):
    """The key: the map's sources, the functions that ran, the global inputs."""
    return sha('%s\n%s\n%s' % (sources_sha, funcs_sha, global_digest))


def map_key(sources, refs, folder=HERE, global_digest=''):
    return combine(sha(sources), function_digest(refs, folder), global_digest)


def reach_digest(folder=HERE, roots=(('import_letsgo_field', 'import_map'),)):
    """sha256 of the NAMES of the functions the make of a map can reach (not their text): it moves when a function is added or removed there, which is
    how a new rule shows (a function no earlier make ran, so no entry lists it)."""
    return hashlib.sha256('\n'.join('%s:%s' % mq for mq in step_reach.call_path(list(roots), folder)).encode()).hexdigest()[:40]


def entry(sources, refs, folder=HERE, global_digest='', reach=''):
    """The record kept for a map: its key, and what the key was made of (the refs, to be read again by the next update, and the reach)."""
    sources_sha, funcs_sha = sha(sources), function_digest(refs, folder)
    return {'key': combine(sources_sha, funcs_sha, global_digest), 'refs': list(refs), 'reach': reach, 'sources': sources_sha, 'funcs': funcs_sha}


def rekey(e, global_digest, reach=None, passes=None):
    """The entry with its key made from its parts and the global inputs as they stand (the parts of a run do not know the final kit and door table)."""
    e = dict(e, key=combine(e['sources'], e['funcs'], global_digest))
    if reach is not None:
        e['reach'] = reach
    if passes is not None:
        e['passes'] = passes
    return e


def load(out):
    p = os.path.join(out, FILE)
    if not os.path.exists(p):
        return {}
    try:
        with open(p, encoding='utf-8') as f:
            d = json.load(f)
    except (OSError, ValueError):
        return {}
    if not isinstance(d, dict) or d.get('version') != VERSION or not isinstance(d.get('maps'), dict):
        return {}
    return {m: e for m, e in d['maps'].items() if isinstance(e, dict)}      # an entry that is not an object is no entry: that map is made again


def format_changed(out):
    """True when the keys file is there but is not of this version or cannot be read as keys (a format change, a cut-off or damaged file): every covered
    map is then made again, not left to the rows' word (S3)."""
    p = os.path.join(out, FILE)
    if not os.path.exists(p):
        return False
    try:
        with open(p, encoding='utf-8') as f:
            d = json.load(f)
    except (OSError, ValueError):
        return True
    return not isinstance(d, dict) or d.get('version') != VERSION or not isinstance(d.get('maps'), dict)


def forget(out, mids, fragments=True):
    """The entries of `mids` taken out of maps.keys.json, and every <map>_key.json a stopped run left: called before a map is made again, so a map made
    again (or stopped) never keeps the key of its old files (F4). Their copies from before the passes go with the keys. Nothing is written when there is
    no keys file."""
    import goes_on      # it reads this module
    mids = set(mids)
    goes_on.drop_before(out, mids)
    state = unpassed(out)
    if mids & set(state['maps']):
        set_unpassed(out, set(state['maps']) - mids, state['passing'])
    if os.path.exists(os.path.join(out, FILE)):
        old = load(out)
        if mids & set(old):
            save(out, {m: e for m, e in old.items() if m not in mids})
    if fragments:
        take_fragments(out)


# import-stop-keeps: a map keeps its key as soon as its files are whole, so a run that stops leaves it to the next. The passes over all the maps made
# (wet rules, borders, walls) run after the last part: until they have, the map is listed here, and the next run runs them over it.
UNPASSED = 'maps.unpassed.json'


def unpassed(out):
    """{'maps': the maps made whose run has not run its passes, 'passing': a run began them and did not end}."""
    try:
        with open(os.path.join(out, UNPASSED), encoding='utf-8') as f:
            d = json.load(f)
        return {'maps': list(d['maps']), 'passing': bool(d.get('passing'))}
    except (OSError, ValueError, KeyError, TypeError):
        return {'maps': [], 'passing': False}


def set_unpassed(out, mids, passing=False):
    p = os.path.join(out, UNPASSED)
    if not mids:
        if os.path.exists(p):
            os.remove(p)
        return
    with open(p + '.part', 'w', encoding='utf-8') as f:
        json.dump({'maps': sorted(mids), 'passing': passing}, f)
    glb_stage.again(os.replace, p + '.part', p)


def keep_made(out, global_digest, reach, passes=None):
    """The key fragments of the maps just made put into maps.keys.json now, and the maps listed as not passed yet. Returns their names."""
    got = take_fragments(out)
    if not got:
        return []
    entries = load(out)
    entries.update({m: rekey(e, global_digest, reach, passes) for m, e in got.items()})
    save(out, entries)
    set_unpassed(out, set(unpassed(out)['maps']) | set(got))
    return sorted(got)


def save(out, entries):
    """Whole, by a temporary name and a rename."""
    p = os.path.join(out, FILE)
    tmp = p + '.part%d' % os.getpid()
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump({'version': VERSION, 'maps': entries}, f, indent=1, sort_keys=True)
    glb_stage.again(os.replace, tmp, p)


def plan(old, now, folder=HERE, global_digest='', forced=(), floor=True, keyed=(), reach='', passes=''):
    """The maps to make again. `old`: the entries the install holds; `now`: {map: {'sources': text}} for the maps the game has. A map is made again
    when it has no entry, when its key (from the refs its entry names, the new sources and the new global inputs) differs or cannot be told, or when a
    recipe row names it (`forced`): a row is a floor, unless the map is in `keyed` (every row that names it was written keyed: its change is in a function
    that already ran for the map) and the functions the make reaches are the same as when the map was made (`reach`: a function added is a new rule, which
    no earlier make ran): then an equal key overrules the row. `floor` false lets an equal key overrule every row. `passes` (pass_digest): a kept map
    whose entry names another is also listed in 'passes': its make stands, the passes run again. Returns {'remake', 'kept', 'why', 'passes'}."""
    remake, kept, why = [], [], {}
    for mid in sorted(now):
        e = old.get(mid)
        if not e:
            remake.append(mid)
            why[mid] = 'no key'
            continue
        try:
            new_key = map_key(now[mid].get('sources', ''), e.get('refs', []), folder, global_digest)
        except Uncomputable as u:
            remake.append(mid)
            why[mid] = 'uncomputable: %s' % u
            continue
        if new_key != e.get('key'):
            remake.append(mid)
            why[mid] = 'key moved'
        elif mid in forced and floor and mid not in keyed:
            remake.append(mid)
            why[mid] = 'a row names it'
        elif mid in forced and floor and e.get('reach') != reach:
            remake.append(mid)
            why[mid] = 'a row names it and the functions its make reaches are not the same (a new rule?)'
        else:
            kept.append(mid)
    return {'remake': remake, 'kept': kept, 'why': why, 'passes': [m for m in kept if passes and old[m].get('passes') != passes]}


def write_fragment(out, mid, e):
    """The entry of a map just made, whole, as <map>_key.json beside its files (a part's folder is moved into the made folder file by file)."""
    p = os.path.join(out, '%s_key.json' % mid)
    tmp = p + '.part%d' % os.getpid()
    with open(tmp, 'w', encoding='utf-8') as f:
        json.dump(e, f)
    glb_stage.again(os.replace, tmp, p)


def take_fragments(out):
    """The entries the parts wrote, removed from the folder: {map: entry}."""
    got = {}
    for name in sorted(os.listdir(out)):
        if name.endswith('_key.json'):
            p = os.path.join(out, name)
            try:
                with open(p, encoding='utf-8') as f:
                    got[name[:-len('_key.json')]] = json.load(f)
            except (OSError, ValueError):
                pass
            os.remove(p)
    return got
