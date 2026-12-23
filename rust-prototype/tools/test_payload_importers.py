"""Setup's payload stages every file an importer needs (BL-3135, and the released scenery importer): for every
importer script that travels in Setup, each module it imports from the project's own tools and each script it names
(the subprocess targets) is staged too, beside it or where it looks. Run from rust-prototype: python -I tools/test_payload_importers.py
Walks the scripts' own imports and string constants; needs git (the payload's own file lists)."""
import ast
import os
import pathlib
import sys

PROTO = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROTO.parent / 'installer'))
import make_payload  # noqa: E402


# Named on purpose and used only in a developer's checkout (import_all.py: the machine lock, absent in Setup's folder).
DEVELOPER_ONLY = {'pc_lock.py', 'test_script_coverage.py', 'conftest.py'}   # (the second: letsgo/test_tools_scripts.py names it to leave it out; a tools test, run in a checkout. The third: a test writes one into a folder of its own)


def staged_layout():
    """{folder relative to tools: {file names}} as stage_import_tools lays them out."""
    return {
        # as they stand under the staged folder: the move modules keep their own folder (moves/)
        'letsgo': {make_payload.staged_name(f) for f in make_payload.letsgo_files()},
        'letsgo_released': {f.name for f in make_payload.letsgo_released_files()},
        '': set(make_payload.TOP_IMPORTERS),
    }


def project_modules():
    """Every module the project's tools hold, by folder: what an import of the project's own could resolve to."""
    out = {}
    for folder in ('', 'letsgo', 'letsgo_released'):
        d = PROTO / 'tools' / folder
        out[folder] = {p.stem for p in d.glob('*.py')}
    return out


def needs(path, folder):
    """(imports of the project's own modules beside it, script and folder names it mentions)."""
    tree = ast.parse(path.read_text(encoding='utf-8'))
    mods = project_modules()[folder]
    imports, mentions = set(), set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            imports |= {a.name.split('.')[0] for a in node.names}
        elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
            imports.add(node.module.split('.')[0])
        elif isinstance(node, ast.Constant) and isinstance(node.value, str):
            if node.value.endswith('.py') or node.value in ('letsgo_released', 'letsgo'):
                mentions.add(node.value)
    return {m for m in imports if m in mods}, mentions


def test_every_staged_importer_finds_what_it_imports_and_runs():
    layout = staged_layout()
    for folder, names in layout.items():
        for name in sorted(n for n in names if n.endswith('.py')):
            imports, mentions = needs(PROTO / 'tools' / folder / name, folder)
            lost = sorted(m + '.py' for m in imports if m + '.py' not in names)
            assert not lost, f'{folder or "tools"}/{name} imports {lost}, which Setup does not stage'
            for m in mentions:
                if m == 'letsgo_released':
                    assert layout['letsgo_released'], f'{name} runs the released importer, which Setup does not stage'
                elif m.endswith('.py') and m not in DEVELOPER_ONLY:
                    # a script of the project's own tools that it names must travel (a name that is no project file is no target)
                    homes = [f for f in layout if (PROTO / 'tools' / f / m).is_file()]
                    assert all(m in layout[f] for f in homes), f'{folder}/{name} names {m}, which Setup does not stage'


def test_every_table_an_importer_opens_beside_the_tools_is_staged():
    """0.10.5's Setup failed to build the Let's Go models: the room importer opens room-plans-released.json, which
    lies in rust-prototype itself, and the package did not hold it. A staged importer may name such a file only if
    Setup stages it (make_payload.PROTO_DATA)."""
    layout = staged_layout()
    for folder, names in layout.items():
        for name in sorted(n for n in names if n.endswith('.py')):
            tree = ast.parse((PROTO / 'tools' / folder / name).read_text(encoding='utf-8'))
            for node in ast.walk(tree):
                if isinstance(node, ast.Constant) and isinstance(node.value, str) and node.value.endswith('.json'):
                    if '/' not in node.value and chr(92) not in node.value and (PROTO / node.value).is_file():
                        assert node.value in make_payload.PROTO_DATA, \
                            f'{folder or "tools"}/{name} opens rust-prototype/{node.value}, which Setup does not stage'


def decomp_paths(path):
    """The strings of a script's code (not its docstrings) that name the decomp: what would build a path into reference/pokefirered."""
    tree = ast.parse(path.read_text(encoding='utf-8'))
    docs = {id(n.body[0].value) for n in ast.walk(tree) if isinstance(n, (ast.Module, ast.FunctionDef, ast.ClassDef, ast.AsyncFunctionDef))
            and n.body and isinstance(n.body[0], ast.Expr) and isinstance(n.body[0].value, ast.Constant)}
    return [n.value for n in ast.walk(tree) if isinstance(n, ast.Constant) and isinstance(n.value, str) and id(n) not in docs
            and (n.value == 'pokefirered' or 'reference/pokefirered' in n.value.replace(chr(92), '/'))]


def test_no_staged_module_opens_the_decomp():
    """A player's PC has no reference/pokefirered: tile_colour.py read FireRed's tile pictures there while Setup ran, and every room with a made piece would
    have stopped. No module Setup stages may name it in its code."""
    found = {f'{folder or "tools"}/{name}': decomp_paths(PROTO / 'tools' / folder / name)
             for folder, names in staged_layout().items() for name in sorted(names) if name.endswith('.py') and not name.startswith('test_')}
    assert not {k: v for k, v in found.items() if v}, {k: v for k, v in found.items() if v}


def test_an_empty_worktree_toolchain_falls_back_to_the_shared_one():
    """A fresh worktree's tools/cargo and tools/rustup hold no toolchain: the payload must use the shared checkout's, not those empty folders."""
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        d = pathlib.Path(d)
        own = d / 'wt' / 'rust-prototype' / 'tools'
        (own / 'cargo').mkdir(parents=True)
        (own / 'rustup').mkdir(parents=True)
        shared = d / 'src' / 'rust-prototype' / 'tools'
        (shared / 'cargo' / 'bin').mkdir(parents=True)
        (shared / 'rustup').mkdir(parents=True)
        assert make_payload.toolchain_root(own, d / 'wt') == shared
        (own / 'cargo' / 'bin').mkdir()
        assert make_payload.toolchain_root(own, d / 'wt') == own
        assert make_payload.toolchain_root(d / 'none', d / 'nowhere' / 'wt', shared=d / 'none2') is None


def scripts_setup_runs():
    """Every script Setup runs, read from Setup's own lists (no copy kept here): install.rs FIRERED_STAGES and the Let's Go STAGES table, and
    every group's `stages` in the joined table (installer/recipes/). 0.19.2 packed a hand-kept list that lacked import_item_icons.py: Setup failed for everyone."""
    import json
    import re
    rs = (PROTO.parent / 'installer' / 'src' / 'install.rs').read_text(encoding='utf-8')
    fired = re.search(r'FIRERED_STAGES: \[&str; \d+\] = \[([^\]]*)\]', rs)
    table = re.search(r'const STAGES: \[\(&str, &str\); \d+\] = \[(.*?)^\];', rs, re.S | re.M)
    assert fired and table, "install.rs: FIRERED_STAGES or the Let's Go STAGES table not found"
    names = set(re.findall(r'"([^"]+\.py)"', fired.group(1))) | set(re.findall(r'\("([^"]+\.py)",', table.group(1)))
    # D-1039: the joined table is in no commit; it is made from the row files by tools/join_recipes.py, as the build does.
    sys.path.insert(0, str(PROTO.parent / 'tools'))
    import join_recipes
    recipes = json.loads(join_recipes.join(PROTO.parent / 'installer' / 'recipes'))['recipes']
    for g in recipes:
        names |= set(g['stages'])
    assert len(names) >= 14, f'too few stage scripts found: {sorted(names)}'
    return names


def test_every_script_setup_runs_is_staged():
    staged = set().union(*staged_layout().values())
    lost = sorted(scripts_setup_runs() - staged)
    assert not lost, f'Setup runs {lost}, which the payload does not stage (installer/make_payload.py): its import fails for every player'


def test_the_world_stage_travels_whole_with_its_layers_and_its_data():
    """2.0.0: the world stage imports from tools/letsgo/world and layers, and lays FireRed's data on the zones. Setup staged neither folder and no
    field.json: every player's Setup would have stopped at the world."""
    staged = {make_payload.staged_name(f) for f in make_payload.letsgo_files()}
    letsgo = PROTO / 'tools' / 'letsgo'
    own = [p for folder in ('world', 'layers') for p in (letsgo / folder).rglob('*')
           if p.is_file() and p.suffix in ('.py', '.json') and not p.name.startswith(('test_', 'conftest')) and 'example' not in p.parts
           and '__pycache__' not in p.parts]
    assert any(p.name == 'make_zone.py' for p in own) and any(p.parent.name == 'rows' for p in own)
    lost = sorted(p.relative_to(letsgo).as_posix() for p in own if p.relative_to(letsgo).as_posix() not in staged)
    assert not lost, lost[:10]
    # a name the released importer holds too is the one in letsgo: that is the folder on the stage's path
    modules = {p.stem: p for p in sorted((PROTO / 'tools').rglob('*.py'), key=lambda p: 'letsgo' in p.parts) if '__pycache__' not in p.parts}
    top = set(make_payload.TOP_IMPORTERS)
    for p in own:
        if p.suffix != '.py':
            continue
        for node in ast.walk(ast.parse(p.read_text(encoding='utf-8'))):
            names = [a.name for a in node.names] if isinstance(node, ast.Import) else [node.module] if isinstance(node, ast.ImportFrom) and node.module and not node.level else []
            for name in (n.split('.')[0] for n in names):
                if name in modules and name not in sys.stdlib_module_names:
                    there = modules[name].relative_to(PROTO / 'tools')
                    assert there.as_posix() in top or (there.parts[0] == 'letsgo' and '/'.join(there.parts[1:]) in staged), f'{p.name} imports {name}, which Setup does not stage'
    assert {'world.json', 'field.json', 'core.json'} <= set(make_payload.IMPORTER_DATA)


if __name__ == '__main__':
    test_an_empty_worktree_toolchain_falls_back_to_the_shared_one()
    test_every_staged_importer_finds_what_it_imports_and_runs()
    test_every_script_setup_runs_is_staged()
    test_no_staged_module_opens_the_decomp()
    test_the_world_stage_travels_whole_with_its_layers_and_its_data()
    print('ok')
    test_every_table_an_importer_opens_beside_the_tools_is_staged()
