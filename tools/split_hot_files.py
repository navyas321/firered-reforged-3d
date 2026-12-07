#!/usr/bin/env python3
"""Re-split the four hot files (field_screen.rs, lib.rs, main.rs, models.rs) of the CURRENT tree into parts, mechanically.

usage: python tools/split_hot_files.py [--src rust-prototype/src] [--map tools/split_hot_files.json]
       python tools/split_hot_files.py --learn <split commit> --src ... --map ...   (writes the map from work/split-hot-files)

What it does (no behaviour change):
- A file is cut into its top-level items (fn, impl, struct, enum, const, static, type, trait, inline `mod`, macro invocations),
  each with the doc comments and attributes in front of it.
- The map (split_hot_files.json) says which part an item went to on work/split-hot-files (by item key: kind and name, and the
  nth of the same key). An item the map does not know (it is new) goes where the item before it went.
- `use` lines, `macro_rules!` (textual order matters), inner attributes and `extern crate` stay in the original file; every
  other item moves whole into `<stem>_partN.rs` (flat in src/, so every scan of src/ and every include_str! still finds it) and
  is reached through `mod <stem>_partN; pub(crate) use <stem>_partN::*;` in the original file (`pub use` in lib.rs).
- An inline `mod x { .. }` becomes `mod x;` with its body in `<stem>_x.rs` (the module path, so every `super::`, is the same).
- What moves is widened so siblings can reach it: a private item, a private field of a moved struct and a private method of a
  moved inherent impl become pub(crate); `pub(super)` becomes pub(crate); `super::` in a moved item is one level up more.
- The few places that read these files as text (controller_routes.rs, the wording check, two tests) are told of the new files.
- CHECK: the items before and after are counted and compared one by one (visibility and the extra `super::` taken out); the run
  stops without writing when they are not the same.
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys

STEMS = {'field_screen.rs': 'field_screen', 'lib.rs': 'lib', 'main.rs': 'main', 'models.rs': 'models'}
ROOTS = {'lib.rs', 'main.rs'}          # crate roots: their parts are children of the root (no extra super::)
KEEP_KINDS = {'use', 'macro_rules', 'extern', 'attr', 'modfile'}   # stay in the original file
ITEM_WORDS = ('fn', 'struct', 'enum', 'union', 'trait', 'const', 'static', 'type', 'mod', 'impl', 'use', 'macro_rules', 'extern')


# ---------------------------------------------------------------------------------------------------------------- lexing
def scan(text):
    """Yield (index, char, kind) where kind is 'code' for a char outside strings, comments and char literals, else None."""
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c == '/' and text.startswith('//', i):
            j = text.find('\n', i)
            j = n if j < 0 else j
            for k in range(i, j):
                yield k, text[k], None
            i = j
            continue
        if c == '/' and text.startswith('/*', i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith('/*', j):
                    depth += 1
                    j += 2
                elif text.startswith('*/', j):
                    depth -= 1
                    j += 2
                else:
                    j += 1
            for k in range(i, j):
                yield k, text[k], None
            i = j
            continue
        m = re.compile(r'(?:b?r)(#*)"').match(text, i) if c in 'rb' and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_')) else None
        if m:
            end = '"' + m.group(1)
            j = text.find(end, m.end())
            j = n if j < 0 else j + len(end)
            for k in range(i, j):
                yield k, text[k], None
            i = j
            continue
        if c == '"' or (c == 'b' and text.startswith('b"', i) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_'))):
            j = i + (2 if c == 'b' else 1)
            while j < n and text[j] != '"':
                j += 2 if text[j] == '\\' else 1
            j = min(n, j + 1)
            for k in range(i, j):
                yield k, text[k], None
            i = j
            continue
        if c == "'":
            # a char literal ('x', '\n', '\u{..}') or a lifetime ('a)
            if i + 1 < n and text[i + 1] == '\\':
                j = text.find("'", i + 2)
                j = n if j < 0 else j + 1
                for k in range(i, j):
                    yield k, text[k], None
                i = j
                continue
            if i + 2 < n and text[i + 2] == "'" and text[i + 1] != "'":
                for k in range(i, i + 3):
                    yield k, text[k], None
                i += 3
                continue
            yield i, c, 'code'
            i += 1
            continue
        yield i, c, 'code'
        i += 1


def chunks(text):
    """Split `text` into top-level chunks: a list of (start, end) so that the pieces joined are the text. A chunk is the trivia
    (blank lines, comments, attributes) in front of an item and the item to its last line; the tail after the last item is a chunk
    of kind trivia (stays in the original file)."""
    out, start = [], 0
    brace = paren = 0
    item_started = False
    pos_after = None
    n = len(text)
    i_prev_end = 0
    last_code_end = 0
    code = [(i, c) for i, c, k in scan(text) if k == 'code']
    idx = 0
    cut_points = []
    item_began_at = None
    j = 0
    while j < len(code):
        i, c = code[j]
        if brace == 0 and paren == 0 and not item_started and not c.isspace():
            if c == '#' and j + 1 < len(code) and code[j + 1][1] in '[!':
                # an attribute: skip to its closing bracket, it belongs to the item that follows
                depth = 0
                k = j + 1
                while k < len(code):
                    ch = code[k][1]
                    if ch == '[':
                        depth += 1
                    elif ch == ']':
                        depth -= 1
                        if depth == 0:
                            break
                    k += 1
                inner = code[j + 1][1] == '!'
                if inner:
                    # an inner attribute is its own chunk (stays in the original file)
                    cut_points.append((k + 1, 'inner'))
                j = k + 1
                continue
            item_started = True
            item_began_at = i
        if item_started:
            if c == '{':
                brace += 1
            elif c == '}':
                brace -= 1
                if brace == 0 and paren == 0:
                    # an item `.. { .. }` ends here, unless a `;` or `,`-free continuation follows (const X: T = S { .. };)
                    k = j + 1
                    while k < len(code) and code[k][1].isspace():
                        k += 1
                    if k < len(code) and code[k][1] == ';':
                        j = k
                        i = code[k][0]
                    cut_points.append((i + 1, 'item'))
                    item_started = False
            elif c in '([':
                paren += 1
            elif c in ')]':
                paren -= 1
            elif c == ';' and brace == 0 and paren == 0:
                cut_points.append((i + 1, 'item'))
                item_started = False
        j += 1
    # turn cut points into chunks that end at the end of the line the item ends on
    pos = 0
    res = []
    for end, what in cut_points:
        e = text.find('\n', end)
        e = n if e < 0 else e + 1
        if e <= pos:
            continue
        res.append((pos, e, what))
        pos = e
    if pos < n:
        res.append((pos, n, 'tail'))
    return res


# --------------------------------------------------------------------------------------------------------------- items
VIS = re.compile(r'^(pub\s*\([^)]*\)\s+|pub\s+)')


def trivia_split(chunk):
    """(trivia, item_text): the lines in front of the item (blank, comments, attributes) and the item from its first real line."""
    lines = chunk.split('\n')
    i = 0
    attr_depth = 0
    while i < len(lines):
        s = lines[i].strip()
        if attr_depth:
            attr_depth += s.count('[') - s.count(']')
            i += 1
            continue
        if s == '' or s.startswith('//') or s.startswith('/*') or s.startswith('*'):
            i += 1
            continue
        if s.startswith('#['):
            attr_depth = s.count('[') - s.count(']')
            i += 1
            continue
        break
    return '\n'.join(lines[:i]) + ('\n' if i else ''), '\n'.join(lines[i:])


def header_of(item):
    """The item's first logical line up to its body, vis removed, whitespace collapsed."""
    h = []
    depth = 0
    for i, c, k in scan(item):
        if k != 'code':
            if c == '\n':
                h.append(' ')
            continue
        if c in '([<' and depth >= 0:
            depth += 1 if c in '([' else 0
        if c in ')]':
            depth -= 1
        if depth == 0 and c in '{;=':
            break
        h.append(c)
    s = re.sub(r'\s+', ' ', ''.join(h)).strip()
    return VIS.sub('', s)


def kind_and_key(item):
    h = header_of(item)
    m = re.match(r'(?:(?:async|unsafe|const|extern(?: "[^"]*")?|default) )*(fn|struct|enum|union|trait|static|type|mod|impl|use|macro_rules!|const)\b\s*([A-Za-z_][A-Za-z0-9_]*)?', h)
    if h.startswith('extern crate'):
        return 'extern', h
    if h.startswith('macro_rules!'):
        return 'macro_rules', h
    if not m:
        return 'macro', h[:80]
    kw = m.group(1)
    if kw == 'impl':
        return 'impl', h
    if kw == 'use':
        return 'use', h
    if kw == 'mod' and not item.rstrip().endswith('}'):
        return 'modfile', 'mod ' + (m.group(2) or h)
    return kw, kw + ' ' + (m.group(2) or h)


def parse_items(text):
    """[(kind, key, trivia, item, whole_chunk)] for a file's text."""
    res = []
    for s, e, what in chunks(text):
        whole = text[s:e]
        if what == 'tail':
            res.append(('tail', 'tail', whole, '', whole))
            continue
        if what == 'inner':
            res.append(('attr', 'inner ' + whole.strip()[:60], whole, '', whole))
            continue
        trivia, item = trivia_split(whole)
        kind, key = kind_and_key(item)
        res.append((kind, key, trivia, item, whole))
    return res


def with_counts(items):
    seen = collections.Counter()
    out = []
    for it in items:
        k = (it[0], it[1])
        out.append((k + (seen[k],), it))
        seen[k] += 1
    return out


# ------------------------------------------------------------------------------------------------------------- widening
def line_states(text):
    """For each line, (brace depth at its start, paren depth at its start, in a comment/string at its start)."""
    depth_b = depth_p = 0
    states = []
    line_start = 0
    code_at = {i: c for i, c, k in scan(text) if k == 'code'}
    inside_at_line = {}
    n = len(text)
    pos = 0
    for ln, line in enumerate(text.split('\n')):
        # a line starts inside a string/comment when its first char is not 'code' and not past a code boundary: approximate by
        # asking whether the first non-space char is code (comment continuation lines start in comments)
        first = None
        for k, ch in enumerate(line):
            if not ch.isspace():
                first = pos + k
                break
        inside = first is not None and first not in code_at
        states.append((depth_b, depth_p, inside))
        for k in range(pos, pos + len(line)):
            ch = code_at.get(k)
            if ch == '{':
                depth_b += 1
            elif ch == '}':
                depth_b -= 1
            elif ch in ('(', '['):
                depth_p += 1
            elif ch in (')', ']'):
                depth_p -= 1
        pos += len(line) + 1
    return states


FIELD = re.compile(r'^(\s*)([A-Za-z_][A-Za-z0-9_]*)\s*:(?!:)')
METHOD = re.compile(r'^(\s*)((?:const |async |unsafe |extern "[^"]*" )*(?:fn|const|static|type) )')


def widen(chunk, kind, key, is_item_in_part):
    """The chunk with every name a sibling part may need made pub(crate)."""
    trivia, item = trivia_split(chunk)
    if kind in ('fn', 'struct', 'enum', 'union', 'trait', 'const', 'static', 'type'):
        item = re.sub(r'^pub\s*\(super\)\s+', 'pub(crate) ', item)
        item = re.sub(r'^pub\s*\(self\)\s+', 'pub(crate) ', item)
        if not VIS.match(item) and not re.match(r'(const|static)\s+_\b', item):
            item = 'pub(crate) ' + item
    elif kind == 'impl' and ' for ' in header_of(item):
        pass
    elif kind == 'macro':
        pass
    # nested names
    inherent_impl = kind == 'impl' and ' for ' not in header_of(item)
    plain_struct = kind in ('struct', 'union')
    if inherent_impl or plain_struct:
        lines = item.split('\n')
        states = line_states(item)
        for n, line in enumerate(lines):
            b, p, inside = states[n]
            if n == 0 or b != 1 or p != 0 or inside:
                continue
            s = line.lstrip()
            if s.startswith('pub(super)') or s.startswith('pub(self)'):
                lines[n] = re.sub(r'pub\s*\((super|self)\)\s+', 'pub(crate) ', line, count=1)
                continue
            if s.startswith('pub') or s.startswith('#') or s.startswith('//') or s.startswith('}'):
                continue
            if plain_struct and FIELD.match(line):
                ind = FIELD.match(line).group(1)
                lines[n] = ind + 'pub(crate) ' + line[len(ind):]
            elif inherent_impl and METHOD.match(line):
                ind = METHOD.match(line).group(1)
                lines[n] = ind + 'pub(crate) ' + line[len(ind):]
        item = '\n'.join(lines)
        if plain_struct and re.match(r'(pub\([^)]*\) |pub )?(struct|union)\s+\w+(<[^>{(]*>)?\s*\(', item):
            # a tuple struct on one line: every private field
            m = re.match(r'^(.*?struct\s+\w+(?:<[^>{(]*>)?\s*\()(.*?)(\)\s*(?:where[^;]*)?;.*)$', item.split('\n')[0], re.S)
            if m and '\n' not in item.rstrip('\n'):
                fields, depth, cur = [], 0, ''
                for ch in m.group(2):
                    if ch in '(<[':
                        depth += 1
                    elif ch in ')>]':
                        depth -= 1
                    if ch == ',' and depth == 0:
                        fields.append(cur)
                        cur = ''
                    else:
                        cur += ch
                fields.append(cur)
                fields = [f if f.strip() == '' or f.strip().startswith('pub') or f.strip().startswith('#') else re.sub(r'^(\s*)', r'\1pub(crate) ', f) for f in fields]
                item = m.group(1) + ','.join(fields) + m.group(3) + ('\n' if chunk.endswith('\n') else '')
            elif '\n' in item.strip():
                raise SystemExit('a tuple struct over several lines is not handled: ' + key)
    return trivia + item


RUN = re.compile(r'(?<![A-Za-z0-9_])((?:super::)+)')


def push_super(chunk):
    """`super::` in an item that moves one module down: one level up more (not in a nested inline mod: none are left in parts)."""
    return RUN.sub(lambda m: m.group(1) + 'super::', chunk)


# ---------------------------------------------------------------------------------------------------------- normalising
def norm(chunk):
    """What an item is, whatever its visibility and however far its `super::` goes: for the before/after comparison."""
    s = re.sub(r'pub\s*\((crate|super|self)\)\s*', '', chunk)
    s = re.sub(r'\s+', ' ', s).strip()
    return s


def flatten(text, owner=''):
    """The multiset of every item of a text, inline modules opened: [(norm_text)], with a module counted as its header alone."""
    out = []
    for kind, key, trivia, item, whole in parse_items(text):
        if kind == 'tail':
            continue
        if kind == 'mod':
            out.append('mod-wrapper ' + key)
            body = item[item.index('{') + 1:item.rindex('}')]
            out.extend(flatten(body))
        elif kind in ('mod', 'modfile'):
            out.append('mod-wrapper ' + key)
        else:
            out.append(norm(trivia + item))
    return out




# -------------------------------------------------------------------------------------------------------------- the map
def part_name(path):
    """`part3` for lib_part3.rs and field_screen/part3.rs; None for a file that holds an inline module's body."""
    m = re.search(r'(part\d+)\.rs$', path)
    return m.group(1) if m else None


def learn(commit, map_path):
    """Read work/split-hot-files (`commit`): where did each item of the files it split go? Writes the map, keyed by the item
    (kind, key, nth of its key) as the file stood before the split (the commit's parent)."""
    base = subprocess.run(['git', 'rev-parse', commit + '~1'], capture_output=True, text=True, check=True).stdout.strip()
    prefix = 'rust-prototype/src/'

    def show(rev, path):
        r = subprocess.run(['git', 'show', rev + ':' + path], capture_output=True)
        return r.stdout.decode('utf-8').replace('\r\n', '\n') if r.returncode == 0 else None

    files = subprocess.run(['git', 'ls-tree', '-r', '--name-only', commit], capture_output=True, text=True).stdout.split('\n')
    final = {}
    for fname, stem in STEMS.items():
        where = {}
        for it in with_counts(parse_items(show(commit, prefix + fname))):
            where[it[0]] = ''
        pieces = [f for f in files if (f.startswith(prefix + stem + '/') if fname not in ROOTS else re.match(re.escape(prefix + stem) + r'_(part\d+|tests)\.rs$', f))]
        for f in sorted(pieces):
            name = part_name(f)
            if name is None:
                continue
            for it in with_counts(parse_items(show(commit, f))):
                if it[1][0] not in ('use', 'tail'):
                    where.setdefault(it[0], name)
        rows = []
        for it in with_counts(parse_items(show(base, prefix + fname))):
            k = it[0]
            rows.append([k[0], k[1], k[2], where.get(k)])
        final[fname] = rows
        lost = [r for r in rows if r[3] is None and r[0] not in ('mod', 'tail', 'use', 'modfile')]
        print('%s: %d items of the old file, %d with no place in the split%s' % (fname, len(rows), len(lost), (': ' + ', '.join(r[1] for r in lost[:6])) if lost else ''))
    json.dump(final, open(map_path, 'w', encoding='utf-8'), indent=0, ensure_ascii=False)


def load_map(path):
    raw = json.load(open(path, encoding='utf-8'))
    return {f: {(r[0], r[1], r[2]): r[3] for r in rows if r[3] is not None} for f, rows in raw.items()}


# ------------------------------------------------------------------------------------------------------------------ run
def place_items(items, table):
    """Where each item goes: '' (stays), a part name, or 'mod' (an inline module, to a file of its own)."""
    place, prev = [], ''
    for key, (kind, k2, trivia, item, whole) in items:
        if kind in ('tail', 'use', 'macro_rules', 'attr', 'extern', 'modfile', 'macro'):
            place.append('')
        elif kind == 'mod':
            place.append('mod')
        else:
            t = table.get(key)
            if t is None:
                t = prev
            place.append(t)
            prev = t
    return place


def build(fname, text, table):
    """The files made from one hot file: {name: text} (the original first), and the multiset of what is in them."""
    stem = STEMS[fname]
    root = fname in ROOTS
    items = with_counts(parse_items(text))
    place = place_items(items, table)
    kept, parts, decl = [], collections.OrderedDict(), []
    after = []
    for (key, (kind, k2, trivia, item, whole)), t in zip(items, place):
        if t == '':
            kept.append(whole)
            if kind != 'tail':
                after.append(norm(trivia + item) if kind != 'modfile' else 'mod-wrapper ' + k2)
        elif t == 'mod':
            name = re.match(r'(?:pub\s*(?:\([^)]*\)\s*)?)?mod\s+(\w+)', item).group(1)
            i0, i1 = item.index('{'), item.rindex('}')
            body = item[i0 + 1:i1]
            lines = body.split('\n')
            if all(l.startswith('    ') or l.strip() == '' for l in lines):
                lines = [l[4:] if l.startswith('    ') else l for l in lines]
            body = '\n'.join(lines).strip('\n') + '\n'
            fn = '%s_%s.rs' % (stem, name)
            parts[fn] = body
            vis = re.match(r'(pub\s*(?:\([^)]*\)\s*)?)?', item).group(0)
            decl.append((trivia.rstrip('\n').split('\n') if trivia.strip() else []) + ['#[path = "%s"]' % fn, '%smod %s;' % (vis, name)])
            after.append('mod-wrapper ' + k2)
            after.extend(flatten(body))
        else:
            fn = '%s_%s.rs' % (stem, t)
            moved = widen(whole, kind, k2, True)
            if not root:
                moved = push_super(moved)
            if fn not in parts:
                parts[fn] = ''
                mod = fn[:-3]
                decl.append(['#[path = "%s"]' % fn, 'mod %s;' % mod, '#[allow(unused_imports)]', '%s use %s::*;' % ('pub' if fname == 'lib.rs' else 'pub(crate)', mod)])
            parts[fn] += moved if moved.endswith('\n') else moved + '\n'
            one = parse_items(moved)
            if len([o for o in one if o[0] != 'tail']) != 1:
                raise SystemExit('%s: item %r did not stay one item when moved' % (fname, k2))
            after.append(norm(unpush(trivia_split(moved)[0] + trivia_split(moved)[1]) if not root else trivia_split(moved)[0] + trivia_split(moved)[1]))
    out = ''.join(kept)
    if not out.endswith('\n'):
        out += '\n'
    out += '\n// tools/split_hot_files.py: the parts of this file (a part is a whole group of its items; nothing else changed).\n'
    for d in decl:
        out += '\n'.join(d) + '\n'
    files = collections.OrderedDict()
    files[fname] = out
    for fn, body in parts.items():
        if part_name(fn):
            head = '//! A part of `%s` moved out of it whole (tools/split_hot_files.py): nothing here changed but visibility.\nuse super::*;\n\n' % fname
            files[fn] = head + body
        else:
            files[fn] = '//! `mod %s` of `%s`, moved out of it whole (tools/split_hot_files.py): nothing here changed.\n' % (fn[len(stem) + 1:-3], fname) + body
    return files, after


def unpush(chunk):
    return RUN.sub(lambda m: m.group(1)[:-len('super::')] if len(m.group(1)) > len('super::') else m.group(1), chunk)


def patch_readers(src, repo, parts_by_file, dry):
    """The few places that read a hot file as text, told of the parts that now hold its code. Returns the files changed."""
    changed = {}

    def edit(path, fn):
        p = os.path.join(repo, path)
        if not os.path.exists(p):
            return
        raw = open(p, 'rb').read().decode('utf-8')
        nl = '\r\n' if '\r\n' in raw else '\n'
        new = fn(raw.replace('\r\n', '\n'))
        if new != raw.replace('\r\n', '\n'):
            changed[path] = new.replace('\n', nl)

    def code_parts(fname):
        return [f for f in parts_by_file.get(fname, []) if part_name(f)]

    # controller_routes.rs reads each screen's source for the keys it reads: the code of main.rs and field_screen.rs is in their parts too
    def routes(t):
        for fname in ('field_screen.rs', 'main.rs'):
            extra = ''.join('    ("%s", include_str!("%s")),\n' % (f, f) for f in code_parts(fname))
            line = '    ("%s", include_str!("%s")),\n' % (fname, fname)
            if line in t and extra and extra not in t:
                t = t.replace(line, line + extra)
        return t
    edit('rust-prototype/src/controller_routes.rs', routes)

    # the wording check reads the strings of main.rs
    def wording(t):
        extra = ', '.join("'rust-prototype/src/%s'" % f for f in code_parts('main.rs'))
        old = "'rust-prototype/src/main.rs',"
        if old in t and extra and extra not in t:
            t = t.replace(old, old + ' ' + extra + ',')
        return t
    edit('.github/scripts/check_wording.py', wording)

    # battle_screen.rs: main.rs must not start a Battle by hand
    def battle(t):
        old = 'assert!(!include_str!("main.rs").contains("Battle::new("));'
        if old in t:
            body = ' || '.join(['include_str!("main.rs").contains("Battle::new(")'] + ['include_str!("%s").contains("Battle::new(")' % f for f in code_parts('main.rs')])
            t = t.replace(old, 'assert!(!(%s));' % body)
        return t
    edit('rust-prototype/src/battle_screen.rs', battle)
    return changed


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--src', default='rust-prototype/src')
    ap.add_argument('--map', default=os.path.join(os.path.dirname(os.path.abspath(__file__)), 'split_hot_files.json'))
    ap.add_argument('--learn')
    ap.add_argument('--check-only', action='store_true')
    a = ap.parse_args()
    if a.learn:
        learn(a.learn, a.map)
        return
    table_all = load_map(a.map)
    written, parts_by_file = {}, {}
    for fname in STEMS:
        raw = open(os.path.join(a.src, fname), 'rb').read().decode('utf-8')
        nl = '\r\n' if '\r\n' in raw else '\n'
        text = raw.replace('\r\n', '\n')
        before = flatten(text)
        files, after = build(fname, text, table_all.get(fname, {}))
        if collections.Counter(before) != collections.Counter(after):
            b, c = collections.Counter(before), collections.Counter(after)
            raise SystemExit('%s: the items before and after differ (%d before, %d after): missing %r, extra %r'
                             % (fname, len(before), len(after), [m[:90] for m in (b - c).elements()][:4], [m[:90] for m in (c - b).elements()][:4]))
        print('%s: %d items before, %d after, in %d files' % (fname, len(before), len(after), len(files)))
        parts_by_file[fname] = [f for f in files if f != fname]
        for fn, body in files.items():
            written[fn] = body.replace('\n', nl)
    # a test that reads field_screen.rs as text (no scene starts with an internal label): the code is in its parts too now
    needle = 'include_str!("field_screen.rs").replace('
    for fn in list(written):
        if needle in written[fn]:
            code = ['include_str!("field_screen.rs")'] + ['include_str!("%s")' % f for f in parts_by_file['field_screen.rs'] if part_name(f)]
            written[fn] = written[fn].replace(needle, '[' + ', '.join(code) + '].concat().replace(')
    repo = os.path.dirname(os.path.abspath(a.src.rstrip('/\\')))
    repo = os.path.dirname(repo)
    patched = patch_readers(a.src, repo, parts_by_file, a.check_only)
    if a.check_only:
        print('check only: nothing written')
        return
    for fn, body in written.items():
        open(os.path.join(a.src, fn), 'wb').write(body.encode('utf-8'))
    for path, body in patched.items():
        open(os.path.join(repo, path), 'wb').write(body.encode('utf-8'))
    print('wrote %d files, patched %d readers' % (len(written), len(patched)))


if __name__ == '__main__':
    main()
