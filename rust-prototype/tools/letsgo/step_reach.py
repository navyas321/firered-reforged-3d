"""The importer code a cached step really reads, found by reading the code (import_cache keys, BUG cache-keys).

`reach(roots)` walks the call path from the named roots over the importer's modules (this folder) and returns what it can reach: every module-level
definition (function, class, constant) the roots mention, directly or through what they mention. `digest(roots)` hashes that reached source, so a
change in a function or file the step cannot reach leaves the key as it was, and a change in one it reaches changes it.

The walk is made to err toward MORE reach, never less:
  - a name is looked up in its own module, then in what the module imported with `from x import y`;
  - `mod.name` (mod a module of this folder, imported with `import mod`) is that module's `name`;
  - an attribute `obj.name` whose object this reader cannot type counts as every method called `name` of every class of the reached modules, and
    every function of that name in them;
  - a class is taken whole (all its methods), with its decorators; a function with its decorators and default arguments;
  - a module's top-level statements that are not definitions (calls, loops, `if`s) are always part of it;
  - a bare module reference (`mod` used as a value, `getattr(mod, ...)`, `__import__`, `importlib`) takes the WHOLE module.
What it cannot see (and the key must therefore name by hand): files the code opens by a path, environment variables it reads, modules it
loads by a computed name, and anything run in another process (`subprocess`): see `literals()` and each step's named list in import_letsgo_field.
"""
import ast
import hashlib
import os

HERE = os.path.dirname(os.path.abspath(__file__))
_DYNAMIC = {'getattr', '__import__', 'importlib', 'eval', 'exec', 'globals', 'vars'}
_cache = {}
_digests = {}   # (roots, wide, the folder's files as they stand) -> digest
_mods = {}      # (path, size, modified time) -> the _Mod read from that file: one read, parse and walk per file per run (a changed file is read again)


def _module(path):
    """(tree, source) of a module file, parsed once per process."""
    st = os.stat(path)
    key = (path, st.st_size, st.st_mtime_ns)
    if key not in _cache:
        with open(path, 'rb') as f:
            raw = f.read()
        _cache[key] = (ast.parse(raw), raw.decode('utf-8'))
    return _cache[key]


class _Mod:
    def __init__(self, folder, name):
        self.name = name
        self.path = os.path.join(folder, name + '.py')
        self.tree, self.src = _module(self.path)
        self.defs = {}              # top-level name -> node (FunctionDef, ClassDef, and Assign/AnnAssign targets)
        self.free = []              # top-level statements that are not definitions: always part of the module
        self.imports = {}           # alias -> module name ('import x [as a]')
        self.froms = {}             # name -> (module name, original name) ('from x import y [as z]')
        self.methods = {}           # method name -> [ClassDef nodes defining it]
        for node in self.tree.body:
            self._top(node)
        for node in ast.walk(self.tree):          # imports inside functions count too
            if isinstance(node, ast.Import):
                for a in node.names:
                    self.imports[(a.asname or a.name).split('.')[0]] = a.name.split('.')[0]
            elif isinstance(node, ast.ImportFrom) and node.module and node.level == 0:
                for a in node.names:
                    self.froms[a.asname or a.name] = (node.module.split('.')[0], a.name)

    def _top(self, node):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            self.defs[node.name] = node
            if isinstance(node, ast.ClassDef):
                for sub in node.body:
                    if isinstance(sub, (ast.FunctionDef, ast.AsyncFunctionDef)):
                        self.methods.setdefault(sub.name, []).append(node)
        elif isinstance(node, (ast.Assign, ast.AnnAssign)):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            names = [n.id for t in targets for n in ast.walk(t) if isinstance(n, ast.Name)]
            if names:
                for n in names:
                    if isinstance(self.defs.get(n), list):
                        self.defs[n].append(node)
                    else:
                        self.defs[n] = [node]
            else:
                self.free.append(node)
        elif isinstance(node, (ast.Import, ast.ImportFrom)):
            pass
        elif isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant):
            pass                                   # the module docstring
        elif isinstance(node, (ast.If, ast.Try)) and all(isinstance(s, (ast.Import, ast.ImportFrom, ast.Assign)) for s in getattr(node, 'body', [])):
            for s in node.body:
                self._top(s)
            self.free.append(node)
        else:
            self.free.append(node)


def _lines(mod):
    """The lines of the module's source as ast.get_source_segment splits them, split once for the module (the splitting was the cost of each call)."""
    if getattr(mod, '_split', None) is None:
        split = getattr(ast, '_splitlines_no_ff', None)
        mod._split = split(mod.src) if split else False
    return mod._split


def _source_segment(mod, node):
    """ast.get_source_segment(mod.src, node, padded=False), the same text, from the module's lines split once."""
    lines = _lines(mod)
    if not lines or getattr(node, 'end_lineno', None) is None or getattr(node, 'end_col_offset', None) is None:
        return ast.get_source_segment(mod.src, node, padded=False)
    first, last = node.lineno - 1, node.end_lineno - 1
    if first == last:
        return lines[first].encode()[node.col_offset:node.end_col_offset].decode()
    text = [lines[first].encode()[node.col_offset:].decode()] + lines[first + 1:last] + [lines[last].encode()[:node.end_col_offset].decode()]
    return ''.join(text)


def _segment(mod, node):
    return _source_segment(mod, node) or ast.dump(node)


def _mod_once(folder, name):
    """The _Mod of a module of the folder, built once for the file as it stands (path, size, modified time)."""
    path = os.path.join(folder, name + '.py')
    st = os.stat(path)
    key = (os.path.abspath(path), st.st_size, st.st_mtime_ns)
    if key not in _mods:
        _mods[key] = _Mod(folder, name)
    return _mods[key]


def _folder_state(folder):
    """Every module file of the folder with its size and modified time."""
    folder = os.path.abspath(folder)
    return folder, tuple((n, st.st_size, st.st_mtime_ns) for n in sorted(_local_modules(folder)) for st in [os.stat(os.path.join(folder, n + '.py'))])


def _local_modules(folder):
    return {f[:-3] for f in os.listdir(folder) if f.endswith('.py') and not f.startswith('test_')}


def reach(roots, folder=HERE, wide=True):
    """{(module, name): source} for everything the roots reach. `roots` is a list of (module, name); name None takes the whole module."""
    local = _local_modules(folder)
    mods = {}

    def mod(name):
        if name not in mods:
            mods[name] = _mod_once(folder, name)
        return mods[name]

    seen = {}
    todo = list(roots)
    whole = set()
    free_done = set()

    def take_module(name):
        if name in free_done:
            return
        free_done.add(name)
        for node in mod(name).free:
            todo.append((name, node))

    while todo:
        item = todo.pop()
        m, what = item
        if m not in local:
            raise ValueError('step_reach: %s is not a module of %s' % (m, folder))
        M = mod(m)
        take_module(m)
        if what is None:
            if m in whole:
                continue
            whole.add(m)
            for n in list(M.defs):
                todo.append((m, n))
            continue
        if isinstance(what, ast.AST):                 # a free statement: its source, then what it mentions
            seen[(m, 'free:%d' % what.lineno)] = _segment(M, what)
            _mentions(what, M, mod, local, todo, mods, wide)
            continue
        if (m, what) in seen:
            continue
        node = M.defs.get(what)
        if node is None:
            if what in M.froms:                        # re-exported name
                todo.append((M.froms[what][0], M.froms[what][1]))
                continue
            raise KeyError('step_reach: %s has no definition %s' % (m, what))
        nodes = node if isinstance(node, list) else [node]
        seen[(m, what)] = '\n'.join(_segment(M, n) for n in nodes)
        for n in nodes:
            _mentions(n, M, mod, local, todo, mods, wide)
    return seen


def _mentions(node, M, mod, local, todo, mods, wide=True):
    for n in ast.walk(node):
        if isinstance(n, ast.Name):
            if n.id in M.defs:
                todo.append((M.name, n.id))
            elif n.id in M.froms and M.froms[n.id][0] in local:
                todo.append(M.froms[n.id])
            elif n.id in M.imports and M.imports[n.id] in local:
                if _bare(node, n):
                    todo.append((M.imports[n.id], None))
            if n.id in _DYNAMIC:
                for m2 in set(M.imports.values()) & local:
                    todo.append((m2, None))
        elif isinstance(n, ast.Attribute):
            base = n.value
            if isinstance(base, ast.Name) and base.id in M.imports and M.imports[base.id] in local:
                target = mod(M.imports[base.id])
                if n.attr in target.defs:
                    todo.append((target.name, n.attr))
                elif n.attr in target.froms:
                    todo.append(target.froms[n.attr])
                else:
                    todo.append((target.name, None))
            elif wide:
                # an object this reader cannot type: every method or function called so in the modules this module can see
                for name in {M.name} | (set(M.imports.values()) & local) | {v[0] for v in M.froms.values() if v[0] in local}:
                    t = mod(name)
                    for cls in t.methods.get(n.attr, ()):
                        todo.append((name, cls.name))
                    if n.attr in t.defs and isinstance(t.defs[n.attr], (ast.FunctionDef, ast.ClassDef)):
                        todo.append((name, n.attr))


def _bare(root, name_node):
    """True when this `mod` name is used as a value (not as the base of an attribute access)."""
    for p in ast.walk(root):
        if isinstance(p, ast.Attribute) and p.value is name_node:
            return False
    return True


def digest(roots, folder=HERE, wide=True):
    """sha256 of the source `reach(roots)` finds, with each piece's module and name; walked once for the folder as it stands (an update asked it again
    for each of 160 maps whose key holds the whole reach: the walk was the update plan's whole time)."""
    key = (tuple(roots), wide, _folder_state(folder))
    if key not in _digests:
        h = hashlib.sha256()
        for (m, name), src in sorted(reach(roots, folder, wide).items(), key=lambda kv: (kv[0][0], str(kv[0][1]))):
            h.update(('%s:%s\n%s\n' % (m, name, src)).encode())
        _digests[key] = h.hexdigest()
    return _digests[key]


def modules(roots, folder=HERE):
    """The modules the roots reach, sorted (for a log line and for the tests)."""
    return sorted({m for m, _ in reach(roots, folder)})


def literals(roots, folder=HERE, suffixes=('.json', '.tbl', '.txt', '.bin', '.csv', '.gfpak', '.bntx', '.png', '.glb', '.tsv', '.yaml')):
    """The string literals of the reached code that look like a data file name: the files the step may open (the key must name them)."""
    out = set()
    for (m, name), src in reach(roots, folder).items():
        try:
            tree = ast.parse(src if not src.startswith((' ', '\t')) else 'if 1:\n' + src)
        except SyntaxError:
            continue
        for n in ast.walk(tree):
            if isinstance(n, ast.Constant) and isinstance(n.value, str) and n.value.endswith(suffixes):
                out.add(n.value)
    return sorted(out)


def call_path(roots, folder=HERE):
    """The functions a step CALLS, read from the call path (the narrow reach: no guess at an untyped object): a list of (module, 'name' or
    'Class.method') for every function called by name, as `mod.name(...)`, or as `self.name(...)` inside a class, from the roots down. Used by the
    tests to notice a new dependency: the key's named lists (import_cache.DOOR_TABLE_FUNCTIONS, RELEASED_FUNCTIONS) must contain each of them."""
    local = _local_modules(folder)
    mods = {}

    def mod(n):
        if n not in mods:
            mods[n] = _Mod(folder, n)
        return mods[n]

    def nodes(m, qual):
        t = mod(m)
        if '.' in qual:
            c, f = qual.split('.')
            cls = t.defs.get(c)
            return [(n, c) for n in getattr(cls, 'body', []) if isinstance(n, ast.FunctionDef) and n.name == f]
        d = t.defs.get(qual)
        return [(d, None)] if isinstance(d, ast.FunctionDef) else []

    seen, order = set(), []

    def walk(m, qual):
        if (m, qual) in seen:
            return
        seen.add((m, qual))
        found = nodes(m, qual)
        if not found:
            return
        order.append((m, qual))
        t = mod(m)
        for node, cls in found:
            for n in ast.walk(node):
                if not isinstance(n, ast.Call):
                    continue
                f = n.func
                if isinstance(f, ast.Name):
                    if f.id in t.defs:
                        if isinstance(t.defs[f.id], ast.ClassDef):
                            walk(m, f.id + '.__init__')
                        else:
                            walk(m, f.id)
                    elif f.id in t.froms and t.froms[f.id][0] in local:
                        walk(*t.froms[f.id])
                elif isinstance(f, ast.Attribute):
                    b = f.value
                    if isinstance(b, ast.Name) and b.id == 'self' and cls:
                        walk(m, cls + '.' + f.attr)
                    elif isinstance(b, ast.Name) and b.id in t.imports and t.imports[b.id] in local:
                        walk(t.imports[b.id], f.attr)
                    else:                       # an object this reader cannot type: every class of this module with such a method
                        for cn in t.methods.get(f.attr, ()):
                            walk(m, cn.name + '.' + f.attr)

    for m, q in roots:
        walk(m, q)
    return sorted(order)


def source_of(module, qual, folder=HERE):
    """The source text of a function or method named `qual` ('name' or 'Class.method') of a module of the folder."""
    mod = _mod_once(folder, module)
    node = mod.defs.get(qual.split('.')[0])
    if '.' in qual:
        node = next(n for n in node.body if isinstance(n, ast.FunctionDef) and n.name == qual.split('.')[1])
    return _segment(mod, node), node, mod


def constants_digest(roots, folder=HERE):
    """sha256 of every top-level statement that is not a function (constants, tables, loops, `if`s, and a class's own non-method statements) of every
    module the roots reach. The traced functions hash the constants of their own module they name; a constant of ANOTHER module, one built from another
    and a top-level statement are in no function's text, so a change in any of them moves this (coarse on purpose: it moves every map, never a stale one)."""
    h = hashlib.sha256()
    for m in modules(roots, folder):
        M = _mod_once(folder, m)
        for node in M.tree.body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                continue
            if isinstance(node, ast.ClassDef):
                for sub in node.body:
                    if not isinstance(sub, (ast.FunctionDef, ast.AsyncFunctionDef)):
                        h.update(('%s.%s:%s\n' % (m, node.name, _segment(M, sub))).encode())
                continue
            if isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant):
                continue
            h.update(('%s:%s\n' % (m, _segment(M, node))).encode())
    return h.hexdigest()


def named_digest(names, folder=HERE):
    """sha256 of the source of each (module, name) of `names`, plus the top-level constants of its module that the function mentions by name."""
    h = hashlib.sha256()
    for m, q in sorted(names):
        src, node, mod = source_of(m, q, folder)
        h.update(('%s.%s\n%s\n' % (m, q, src)).encode())
        used = sorted({n.id for n in ast.walk(node) if isinstance(n, ast.Name) and isinstance(mod.defs.get(n.id), list)})
        for u in used:
            for a in mod.defs[u]:
                h.update(('%s:%s=%s\n' % (m, u, _segment(mod, a))).encode())
    return h.hexdigest()
