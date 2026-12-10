"""Every shader of the game declares each name once (v0.19.1 and v0.19.2 shipped letsgo_field.wgsl with two `fn srgb_decode`: Bevy's shader composer
stops with "redefinition of `srgb_decode`", the Let's Go field material never builds, and every Let's Go model vanishes while its shadow still
falls). The shaders are the file shaders/letsgo_field.wgsl and each `const WGSL: &str = r#"..."#` of src/*.rs. A name (fn, struct, const, override,
var, alias) declared twice in one shader is a fault, unless the two stand in the two sides of one #ifdef/#else; a name that the shader #imports
and also declares is the same fault. Text only: the compile itself (Bevy's composer, the way the game builds a pipeline) happens on the GPU and
is not in this test set, so the game's own pipeline report and the play test's log check carry that."""
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
PROTO = os.path.abspath(os.path.join(HERE, '..', '..'))
DECL = re.compile(r'^\s*(?:fn|struct|const|override|alias)\s+([A-Za-z_][A-Za-z0-9_]*)|^\s*(?:@[^\n]*?\s)?var(?:<[^>]*>)?\s+([A-Za-z_][A-Za-z0-9_]*)')


def sources():
    out = {}
    path = os.path.join(PROTO, 'shaders', 'letsgo_field.wgsl')
    out['shaders/letsgo_field.wgsl'] = open(path, encoding='utf-8').read()
    src = os.path.join(PROTO, 'src')
    for name in sorted(os.listdir(src)):
        if not name.endswith('.rs'):
            continue
        text = open(os.path.join(src, name), encoding='utf-8').read()
        for k, m in enumerate(re.finditer(r'const WGSL: &str = r#"(.*?)"#;', text, re.S)):
            out[f'src/{name}#{k}'] = m.group(1)
    return out


def declared(text):
    """[(name, line, branch path)] for the declarations at brace depth 0, and the imported names."""
    text = re.sub(r'/\*.*?\*/', lambda m: '\n' * m.group(0).count('\n'), text, flags=re.S)
    depth = 0
    stack = []  # (ifdef id, branch)
    n_if = 0
    names, imported = [], []
    pending_import = None
    for no, raw in enumerate(text.split('\n'), 1):
        line = raw.split('//')[0]
        s = line.strip()
        if pending_import is not None:
            pending_import += ' ' + s
            if pending_import.count('{') <= pending_import.count('}'):
                imported.append((pending_import, no, tuple(stack)))
                pending_import = None
            continue
        if s.startswith('#ifdef') or s.startswith('#ifndef') or s.startswith('#if '):
            n_if += 1
            stack.append((n_if, 0))
            continue
        if s.startswith('#else'):
            i, b = stack.pop()
            stack.append((i, b + 1))
            continue
        if s.startswith('#endif'):
            stack.pop()
            continue
        if s.startswith('#import'):
            if s.count('{') > s.count('}'):
                pending_import = s
            else:
                imported.append((s, no, tuple(stack)))
            continue
        if depth == 0:
            m = DECL.match(line)
            if m:
                names.append((m.group(1) or m.group(2), no, tuple(stack)))
        depth += line.count('{') - line.count('}')
    return names, imported


def imported_names(clause):
    """The names a `#import a::b::{c, d::e as f, g}` brings in: the last segment of each path, or its alias."""
    body = clause[len('#import'):].strip()
    found = []
    for piece in re.split(r'[{},]', body):
        piece = piece.strip()
        if not piece or piece.endswith('::'):
            continue
        alias = re.search(r'\bas\s+([A-Za-z_][A-Za-z0-9_]*)$', piece)
        found.append(alias.group(1) if alias else piece.split('::')[-1].strip())
    return found


def together(a, b):
    """Whether two branch paths can both hold: they do unless one #ifdef has them on its two sides."""
    da = dict(a)
    return not any(i in da and da[i] != br for i, br in b)


def faults(text):
    names, imported = declared(text)
    out = []
    for k, (n, no, path) in enumerate(names):
        for m, no2, path2 in names[k + 1:]:
            if n == m and together(path, path2):
                out.append(f'`{n}` is declared at line {no} and again at line {no2}')
    for clause, no, path in imported:
        for imp in imported_names(clause):
            for n, no2, path2 in names:
                if n == imp and together(path, path2):
                    out.append(f'`{n}` is imported at line {no} and declared at line {no2}')
    return out


def test_every_shader_declares_each_name_once():
    bad = {}
    for where, text in sources().items():
        f = faults(text)
        if f:
            bad[where] = f
    assert not bad, bad


def test_the_check_sees_a_name_declared_twice_and_leaves_the_two_sides_of_an_ifdef_alone():
    twice = 'fn a(x: f32) -> f32 { return x; }\nfn b() {}\nfn a(y: f32) -> f32 {\n    return y;\n}\n'
    assert len(faults(twice)) == 1 and '`a`' in faults(twice)[0]
    sides = '#ifdef X\nfn a() {}\n#else\nfn a() {}\n#endif\n'
    assert faults(sides) == []
    inner = 'fn a() {\n    let a = 1.0;\n}\n'
    assert faults(inner) == []
    imp = '#import bevy_pbr::{\n    pbr_functions::alpha_discard,\n}\nfn alpha_discard() {}\n'
    assert len(faults(imp)) == 1
