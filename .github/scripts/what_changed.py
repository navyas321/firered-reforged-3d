"""What an everyday pull request's check must run (build.yml's "decide" job asks; the table of cases is below).

usage: what_changed.py <from> <head> [labels]   prints build=, game=, setup=, package=, tools=, shaders=, battle=, playtest=, tour= lines for
                                       $GITHUB_OUTPUT (labels: the pull request's labels, comma separated)
       what_changed.py --test          runs the table of cases (no git)

The comparison is from the commit the branch was CUT at (the merge base), never from the base's newest commit: compared
with the newest one, everything merged into the base since then counted as this branch's change (pull request #312 changed
the README and one picture, and the smoke runner's and the machine lock's tests ran because 0.10.6's notes had gone into
main meanwhile).
"""
import pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[2]


def payload_files():
    """D-1060 (5): the files of rust-prototype/ that installer/make_payload.py stages, READ from make_payload.py and installer/src/install.rs (no list of
    ours): the import tools (TOP_IMPORTERS = install.rs's FIRERED_STAGES, every top-level file of tools/letsgo but render_*, all of tools/letsgo_released),
    the tables PROTO_DATA names (ROOM_DATA among them), the symbol tables, and what stage_game copies from the game's output: rust-prototype/data/*.json
    (build.ps1 copies data/*.json to output/data) and the shaders (the assets shaders and textures: build.ps1 copies shaders/ into assets/). Returns a regex.
    A list it cannot read stops with the list's name."""
    mp = (ROOT / 'installer/make_payload.py').read_text(encoding='utf-8')
    inst = (ROOT / 'installer/src/install.rs').read_text(encoding='utf-8')
    m = re.search(r'FIRERED_STAGES: \[&str; \d+\] = \[([^\]]*)\]', inst)
    stages = re.findall(r'"([^"]+\.py)"', m.group(1)) if m else []
    room = re.search(r'^ROOM_DATA = \(([^)]*)\)', mp, re.M)
    proto = re.search(r'^PROTO_DATA = \(([^)]*)\)', mp, re.M)
    tables = re.findall(r"'([^']+\.json)'", (proto.group(1) if proto else '') + (room.group(1) if room else ''))
    symbols = re.findall(r"'([^']+\.tsv)'", mp)
    for what, got in (('FIRERED_STAGES in installer/src/install.rs', stages), ('PROTO_DATA / ROOM_DATA in installer/make_payload.py', tables), ('the symbol tables (.tsv) in installer/make_payload.py', symbols)):
        if not got:
            raise SystemExit(f'what_changed: cannot read {what}: Setup\'s list of staged files is not known, so the package check cannot be decided')
    if "'tools/letsgo'" not in mp or "'tools/letsgo_released'" not in mp:
        raise SystemExit('what_changed: installer/make_payload.py no longer stages tools/letsgo and tools/letsgo_released as read here')
    names = lambda xs: '|'.join(re.escape(x) for x in xs)
    return (r'rust-prototype/(tools/(' + names(stages) + r')$|tools/letsgo/(?!render_)[^/]+$|tools/letsgo_released/|(' + names(tables) + r')$'
            r'|data/symbols/(' + names(symbols) + r')$|data/[^/]+\.json$|shaders/)')


def bin_only_modules():
    """D-1060 (4): the modules only the game's own program (src/main.rs) declares, READ from src/main.rs and src/lib.rs: a change in one of them cannot
    change a test of the library (cargo test --lib)."""
    mod = lambda f: set(re.findall(r'^\s*(?:pub(?:\([a-z]+\))?\s+)?mod\s+(\w+)\s*;', (ROOT / 'rust-prototype/src' / f).read_text(encoding='utf-8'), re.M))
    lib, bin_ = mod('lib.rs'), mod('main.rs')
    if not lib or not bin_:
        raise SystemExit('what_changed: cannot read the modules of rust-prototype/src/lib.rs and main.rs')
    return bin_ - lib


def bin_only(name, modules):
    m = re.match(r'rust-prototype/src/(?:([A-Za-z0-9_]+)/|([A-Za-z0-9_]+)\.rs$)', name)
    return bool(m) and (m.group(1) or m.group(2)) in modules or name == 'rust-prototype/src/main.rs'

# Every file whose tests read the README, and the README's lines they read. A README change that leaves these lines as
# they are cannot change any test, so it needs no build. A new reader that is not named here makes every README change
# build (readers() finds it), so this list cannot go stale unseen.
README_READERS = {'installer/src/ui.rs', 'rust-prototype/src/gamepad.rs', 'rust-prototype/tests/readme_facts.rs'}
PLAY_TEST_FILES = {'rust-prototype/playtest-route.json', 'rust-prototype/playtest-results.json'}
# D-1057: three checks run only for the files they read (each list read from the repo; a workflow or script change runs them all).
# battle: the trainer census (rust-prototype/src/field_screen/trainer_census.rs, `slow_every_trainer_battle_ends`) plays every trainer team through the
# battle engine and its data: battle*.rs, engine*.rs (battle.rs, battle_data.rs, battle_screen.rs, engine.rs, engine_items.rs, engine_sweep.rs ...), the
# files the census and the engine read (item_use.rs, held_items.rs, trainer_tower.rs, master_trainers.rs, added_moves/species/items.rs), the trainer data
# (master-trainers.json, data/battle_all*.json, data/trainer_tower*.json) and the importer of battle_all.
BATTLE = (r'rust-prototype/src/(battle[a-z_]*|engine[a-z_]*|item_use|held_items|trainer_tower|master_trainers|added_(moves|species|items)|field_screen/trainer_census)\.rs$'
          r'|rust-prototype/(master-trainers\.json|data/(battle_all|trainer_tower)[^/]*\.json|tools/import_battle_all\.py)$')
# gamecode (D-1062): the game's own tests (the library's and the program's, `build.ps1`) run only when a file the game is built from or its tests read changes:
# rust-prototype/src, app, app-base, tests, shaders, data, fonts, the Cargo files, build.rs, the tables in rust-prototype/ itself (*.json, licences-allowed.txt) and the
# tools files and recipes the game includes (installer/recipes and tools/join_recipes.py, which build.rs joins into the exe). test() checks every include_str!/include_bytes!
# path of the game's sources against this list, so a file a source starts to include cannot be left out unseen.
GAMECODE = (r'rust-prototype/(src|app|app-base|tests|shaders|data|fonts)/|rust-prototype/((app|app-base)/)?Cargo\.(toml|lock)$|rust-prototype/(build\.rs|\.cargo/|[^/]+\.json$|licences-allowed\.txt$)'
            r'|rust-prototype/tools/(battle-art-files\.txt|import_music\.py|letsgo/letsgo_kinds\.json|reach-allow\.json)$|installer/recipes/|tools/join_recipes\.py$')
# importers: the step "The importers' own tests, and the checks over the data just made" (D-1059) runs for an importer (rust-prototype/tools/letsgo/**, the
# tools/*.py importers, generators and their tests, tools/*.json tables), the data-making step (tools/make_data.ps1 and fetch-modern.ps1, fetch-reference.ps1,
# which it runs, step.py, import_field.py, import_modern.py), the decomp data (rust-prototype/data/**, rust-prototype/*.json: rooms.json and the other
# tables the importers read), what Setup stages for them (installer/make_payload.py, installer/recipes/**, tools/join_recipes.py), and the documents the
# step's checks read (docs/known-faults.json, docs/needs.json, SUPPORT.md, .github/ISSUE_TEMPLATE/, .github/release/, and the README lines the tests read).
IMPORTERS = (r'rust-prototype/(tools/letsgo/|tools/[^/]+\.(py|json)$|tools/(make_data|fetch-modern|fetch-reference)\.ps1$|data/|(?!playtest-)[^/]+\.json$)'
             r'|installer/(make_payload\.py$|recipes/)|tools/join_recipes\.py$|docs/(known-faults|needs)\.json$|SUPPORT\.md$|\.github/(ISSUE_TEMPLATE|release)/')
READS_README = r'include_str!\("[./]*README\.md"\)|join\("(\.\./)?README\.md"\)'


def checked_lines(readme):
    """The README's lines the tests read, in order."""
    lines = readme.replace('\r\n', '\n').split('\n')
    out = list(lines[:3])
    table = False
    for i, line in enumerate(lines):
        table = line.startswith('| Area | State |') or (table and line.startswith('|'))
        marks = ('The game is built from', '**Made from scratch.**', 'is not used yet. It is planned as the source', 'Throw a Pok')
        if table or any(m in line for m in marks):
            out.append(line)
        # Setup's sentence about the games it does not read stands right after this line.
        if line.startswith('Without any of them you can still play'):
            out += [line] + [l for l in lines[i + 1:] if l.strip()][:1]
    return out


def decide(names, readme_same, labels=()):
    """names: the files changed. readme_same: the README's checked lines are as they were. labels: the pull request's labels."""
    words = lambda n: n.endswith('.md') or (n.startswith('docs/') and n != 'docs/how-far-you-can-go.json')
    code = [n for n in names if not words(n)]
    readme = 'README.md' in names and not readme_same
    ours = [n for n in code if n != 'docs/how-far-you-can-go.json']
    workflow = any(re.match(r'\.github/(workflows|scripts)/', n) for n in code)
    # The whole Setup file (game exe, packaging, install smoke): what it ships or builds from, except Setup's own sources,
    # whose tests and build say enough for an everyday change (the release's check always packages).
    own = [n for n in code if re.match(r'installer/(src/|assets/|build\.rs$|Cargo\.(toml|lock)$)', n)]
    # D-1060 (5): a file of rust-prototype/ makes the Setup file only when make_payload.py stages it (`payload_files`, read from it), or builds the game exe it
    # stages from (a Cargo file or build.rs of the game). Not the smoke runner, the play test's files, take-shots.ps1, smoke-map.json, .gitignore ...
    staged = re.compile(payload_files())
    beside = [n for n in ours if n.startswith('rust-prototype/') and (staged.match(n) or re.match(r'rust-prototype/((app|app-base)/)?Cargo\.(toml|lock)$|rust-prototype/build\.rs$', n))]
    package = bool(workflow or beside or 'VERSION' in names or [n for n in code if n.startswith('installer/') and n not in own])
    setup = bool(package or own or readme)
    tools = workflow or any(
        re.match(r'rust-prototype/tools/((run-smoke|smokes|pc-lock|playtest|tour-plan|run-slow-tests|test-run-smoke|test-pc-lock|test-playtest|test-tour-plan|test-run-slow-tests)\.ps1|smoke-map\.json)$', n) for n in names)
    build = bool(code or readme)
    game = package or readme or any(n not in own for n in code)
    # The test that compiles every shader of the game (cargo feature shader-check) runs for a change to a shader or a Cargo file of the game, or to
    # the test itself; a release build runs it whatever changed (build.yml).
    # (The game's own passes keep their WGSL in a const of their source file: battle_start, darkness, mosaic, versus_backdrop, weather_screen.)
    shaders = any(re.match(r'rust-prototype/(shaders/|((app|app-base)/)?Cargo\.(toml|lock)$|src/(shader_compile|battle_start|darkness|mosaic|versus_backdrop|weather_screen)\.rs$)', n) or n.endswith('.wgsl') for n in names)
    battle = bool(workflow or any(re.match(BATTLE, n) for n in code))
    # The play test runner's and the map tour's tests are already limited to their own files by `tools`; a label runs them for any pull request.
    playtest_label = 'playtest-tests' in labels
    tour_label = 'tour-tests' in labels
    # D-1060 (4): the library's tests (cargo test --lib) run unless every changed file that is not words is a module only the game's own program declares.
    modules = bin_only_modules()
    libtests = bool(workflow or readme or not code or not all(bin_only(n, modules) for n in code))
    gamecode = bool(workflow or readme or any(re.match(GAMECODE, n) for n in code))
    importers = bool(workflow or readme or any(re.match(IMPORTERS, n) for n in names))
    return {'build': build, 'game': game, 'setup': setup, 'package': package, 'tools': tools, 'shaders': shaders, 'battle': battle, 'importers': importers,
            'playtest_label': playtest_label, 'tour_label': tour_label, 'libtests': libtests, 'gamecode': gamecode}


CASES = [
    # what changed, the README's checked lines as they were?      build  game   setup  package tools  shaders
    (['README.md', 'docs/PICTURES.md', 'docs/screenshots/a.jpg'], True, (0, 0, 0, 0, 0, 0)),  # words and pictures
    (['docs/DEVELOPMENT.md', '.github/release/NOTES.md'], True, (0, 0, 0, 0, 0, 0)),
    (['README.md'], False, (1, 1, 1, 0, 0, 0)),                        # a line the tests read: those tests
    (['README.md', 'docs/how-far-you-can-go.json'], False, (1, 1, 1, 0, 0, 0)),
    (['rust-prototype/src/free.rs'], True, (1, 1, 0, 0, 0, 0)),        # the game only: no Setup
    (['rust-prototype/tests/readme_facts.rs'], True, (1, 1, 0, 0, 0, 0)),
    (['rust-prototype/src/free.rs', 'README.md'], True, (1, 1, 0, 0, 0, 0)),
    (['installer/src/ui.rs'], True, (1, 0, 1, 0, 0, 0)),               # Setup's own source: its tests and build, no game
    (['installer/src/ui.rs', 'rust-prototype/src/free.rs'], True, (1, 1, 1, 0, 0, 0)),
    (['installer/make_payload.py'], True, (1, 1, 1, 1, 0, 0)),         # what Setup ships: the whole Setup file
    (['installer/recipes/letsgo_rooms/a-row.json'], True, (1, 1, 1, 1, 0, 0)),
    (['installer/test-setup.ps1'], True, (1, 1, 1, 1, 0, 0)),
    (['rust-prototype/tools/letsgo/rooms.py'], True, (1, 1, 1, 1, 0, 0)),
    (['rust-prototype/rooms.json'], True, (1, 1, 1, 1, 0, 0)),
    (['rust-prototype/shaders/a.wgsl'], True, (1, 1, 1, 1, 0, 1)),
    (['rust-prototype/src/darkness.rs'], True, (1, 1, 0, 0, 0, 1)),        # a pass whose WGSL is a const in its source file
    (['rust-prototype/tools/pc-lock.ps1'], True, (1, 1, 0, 0, 1, 0)),  # the smoke runner or the machine lock: their tests, no Setup file (D-1060: make_payload.py does not stage them)
    (['rust-prototype/tools/playtest.ps1'], True, (1, 1, 0, 0, 1, 0)),  # the play test runner
    (['rust-prototype/tools/tour-plan.ps1'], True, (1, 1, 0, 0, 1, 0)),  # the tour's plan, its own test
    (['rust-prototype/tools/run-slow-tests.ps1'], True, (1, 1, 0, 0, 1, 0)),  # the slow tests' runner: its own test
    (['rust-prototype/playtest-route.json'], True, (1, 1, 0, 0, 0, 0)),  # the play test's route: Setup does not ship it
    (['rust-prototype/playtest-results.json'], True, (1, 1, 0, 0, 0, 0)),  # the play test's result: the README test reads it
    (['VERSION', '.github/release/NOTES.md', 'README.md'], True, (1, 1, 1, 1, 0, 0)),
    (['.github/workflows/build.yml'], True, (1, 1, 1, 1, 1, 0)),       # this check itself: everything
    (['rust-prototype/Cargo.toml'], True, (1, 1, 1, 1, 0, 1)),      # the shader check: a Cargo file, the test itself, a shader of any folder
    (['rust-prototype/Cargo.lock'], True, (1, 1, 1, 1, 0, 1)),
    (['rust-prototype/app/Cargo.toml'], True, (1, 1, 1, 1, 0, 1)),  # the game app's Cargo file (the workspace's second package)
    (['rust-prototype/app-base/Cargo.toml'], True, (1, 1, 1, 1, 0, 1)),  # the shared types' Cargo file (the third)
    (['rust-prototype/app-base/src/lib.rs'], True, (1, 1, 0, 0, 0, 0)),  # the shared types: the game only, as src/free.rs
    (['rust-prototype/src/shader_compile.rs'], True, (1, 1, 0, 0, 0, 1)),
    (['rust-prototype/src/free.rs', 'rust-prototype/src/free.wgsl'], True, (1, 1, 0, 0, 0, 1)),
    (['installer/Cargo.toml'], True, (1, 0, 1, 0, 0, 0)),            # Setup's Cargo file is not the game's
    (['LICENSE'], True, (1, 1, 0, 0, 0, 0)),
]


# D-1057 / D-1059: the checks that run only for their files or labels:      battle importers playtest_label tour_label
CASES2 = [
    (['rust-prototype/src/free.rs'], (), (0, 0, 0, 0)),                     # the game's other code: none of them
    (['README.md', 'docs/PICTURES.md'], (), (0, 0, 0, 0)),
    (['rust-prototype/src/battle.rs'], (), (1, 0, 0, 0)),
    (['rust-prototype/src/battle_screen.rs'], (), (1, 0, 0, 0)),
    (['rust-prototype/src/engine.rs'], (), (1, 0, 0, 0)),
    (['rust-prototype/src/engine_items.rs'], (), (1, 0, 0, 0)),
    (['rust-prototype/src/field_screen/trainer_census.rs'], (), (1, 0, 0, 0)),
    (['rust-prototype/src/master_trainers.rs'], (), (1, 0, 0, 0)),
    (['rust-prototype/master-trainers.json'], (), (1, 1, 0, 0)),            # trainer data, and a table the importers read
    (['rust-prototype/data/battle_all-provenance.json'], (), (1, 1, 0, 0)),
    (['rust-prototype/tools/import_battle_all.py'], (), (1, 1, 0, 0)),
    (['rust-prototype/src/field_screen.rs'], (), (0, 0, 0, 0)),             # not the census file
    (['rust-prototype/tools/letsgo/rooms.py'], (), (0, 1, 0, 0)),           # importers
    (['rust-prototype/tools/import_field.py'], (), (0, 1, 0, 0)),
    (['rust-prototype/tools/test_world_objects.py'], (), (0, 1, 0, 0)),
    (['rust-prototype/tools/walkable-sets.json'], (), (0, 1, 0, 0)),
    (['rust-prototype/tools/make_data.ps1'], (), (0, 1, 0, 0)),             # the data-making step
    (['rust-prototype/tools/fetch-modern.ps1'], (), (0, 1, 0, 0)),
    (['rust-prototype/data/world-report.json'], (), (0, 1, 0, 0)),          # the decomp data
    (['rust-prototype/rooms.json'], (), (0, 1, 0, 0)),
    (['installer/recipes/letsgo_rooms/a-row.json'], (), (0, 1, 0, 0)),
    (['installer/make_payload.py'], (), (0, 1, 0, 0)),
    (['docs/known-faults.json'], (), (0, 1, 0, 0)),                         # a document the step's checks read
    (['SUPPORT.md'], (), (0, 1, 0, 0)),
    (['rust-prototype/playtest-route.json'], (), (0, 0, 0, 0)),             # the play test's own table is no importer's
    (['rust-prototype/tools/playtest.ps1'], (), (0, 0, 0, 0)),              # `tools` (not these outputs) says the play test runner's tests run
    (['rust-prototype/src/free.rs'], ('playtest-tests',), (0, 0, 1, 0)),    # a label runs its check for any change
    (['rust-prototype/src/free.rs'], ('tour-tests',), (0, 0, 0, 1)),
    (['rust-prototype/src/free.rs'], ('tour-tests', 'playtest-tests', 'game-exe'), (0, 0, 1, 1)),
    (['rust-prototype/src/free.rs'], ('game-exe',), (0, 0, 0, 0)),          # another label runs none
    (['.github/workflows/build.yml'], (), (1, 1, 0, 0)),                    # the check itself: the census and the importers' step
    (['.github/scripts/what_changed.py'], (), (1, 1, 0, 0)),
]
KEYS2 = ('battle', 'importers', 'playtest_label', 'tour_label')
# D-1062: does a change run the game's tests (`gamecode`)? (README lines the tests read count: see CASES.)
CASES4 = [
    (['rust-prototype/src/free.rs'], 1),
    (['rust-prototype/app/src/main.rs'], 1),
    (['rust-prototype/app-base/src/lib.rs'], 1),
    (['rust-prototype/tests/readme_facts.rs'], 1),
    (['rust-prototype/shaders/a.wgsl'], 1),
    (['rust-prototype/data/core.json'], 1),
    (['rust-prototype/Cargo.lock'], 1),
    (['rust-prototype/build.rs'], 1),
    (['rust-prototype/rooms.json'], 1),
    (['installer/recipes/letsgo_rooms/a-row.json'], 1),
    (['tools/join_recipes.py'], 1),
    (['.github/workflows/build.yml'], 1),
    (['rust-prototype/tools/run-smoke.ps1'], 0),                  # tools, Setup's own source, importers' tests: not the game's tests
    (['rust-prototype/tools/letsgo/rooms.py'], 0),
    (['rust-prototype/tools/letsgo/letsgo_kinds.json'], 1),        # a file the game includes
    (['rust-prototype/tools/test_world_objects.py'], 0),
    (['installer/src/ui.rs'], 0),
    (['installer/make_payload.py'], 0),
    (['VERSION'], 0),
    (['rust-prototype/.gitignore'], 0),
    (['docs/DEVELOPMENT.md'], 0),
]
# D-1060: what makes the Setup file (`package`) and the library's tests (`libtests`): bin-only modules are read from src/main.rs, so the names below are checked
# against the files themselves when the table runs.
CASES3 = [
    # names                                                                     package libtests
    (['rust-prototype/src/field_screen.rs'], (0, 0)),                           # a module only main.rs declares: no library test
    (['rust-prototype/src/field_screen/trainer_census.rs'], (0, 0)),
    (['rust-prototype/src/field_screen.rs', 'rust-prototype/src/battle_director.rs'], (0, 0)),
    (['rust-prototype/src/main.rs'], (0, 0)),
    (['rust-prototype/src/engine.rs'], (0, 1)),                                 # a module of lib.rs: both
    (['rust-prototype/src/field_screen.rs', 'rust-prototype/src/engine.rs'], (0, 1)),
    (['rust-prototype/src/lib.rs'], (0, 1)),
    (['rust-prototype/app-base/src/lib.rs'], (0, 1)),
    (['rust-prototype/data/core.json'], (1, 1)),                                # data: both (and staged)
    (['rust-prototype/tests/readme_facts.rs'], (0, 1)),
    (['rust-prototype/src/field_screen.rs', 'rust-prototype/tools/run-smoke.ps1'], (0, 1)),  # a file that is no bin-only module: both
    (['README.md'], (0, 1)),                                                    # words only: nothing built, and `libtests` is read only with a build
    (['.github/workflows/build.yml'], (1, 1)),
    (['rust-prototype/tools/run-smoke.ps1'], (0, 1)),                           # not staged by make_payload.py
    (['rust-prototype/tools/playtest.ps1'], (0, 1)),
    (['rust-prototype/tools/take-shots.ps1'], (0, 1)),
    (['rust-prototype/tools/smoke-map.json'], (0, 1)),
    (['rust-prototype/.gitignore'], (0, 1)),
    (['rust-prototype/tools/letsgo/rooms.py'], (1, 1)),                         # staged: tools/letsgo
    (['rust-prototype/tools/letsgo/render_preview.py'], (0, 1)),                # but not the Blender preview scripts
    (['rust-prototype/tools/letsgo/sub/a.py'], (0, 1)),                         # nor a folder under it
    (['rust-prototype/tools/letsgo_released/import_letsgo_field.py'], (1, 1)),
    (['rust-prototype/tools/import_item_icons.py'], (1, 1)),                    # a FIRERED_STAGES importer
    (['rust-prototype/tools/test_import_item_icons.py'], (0, 1)),               # its test is not staged
    (['rust-prototype/rooms.json'], (1, 1)),                                    # PROTO_DATA / ROOM_DATA
    (['rust-prototype/people-models.json'], (1, 1)),
    (['rust-prototype/master-trainers.json'], (1, 1)),
    (['rust-prototype/room-plans-released.json'], (1, 1)),
    (['rust-prototype/data/symbols/firered.tsv'], (1, 1)),
    (['rust-prototype/shaders/a.wgsl'], (1, 1)),
    (['rust-prototype/Cargo.toml'], (1, 1)),
    (['rust-prototype/playtest-route.json'], (0, 1)),
    (['installer/make_payload.py'], (1, 1)),
    (['VERSION'], (1, 1)),
]


def test():
    bad = 0
    for names, same, want in CASES:
        got = tuple(int(v) for k, v in decide(names, same).items() if k not in KEYS2 and k not in ('libtests', 'gamecode'))
        if got != want:
            bad += 1
            print(f'FAILED {names} (README lines as they were: {same}): {got}, expected {want}')
    for names, labels, want in CASES2:
        got = tuple(int(decide(names, True, labels)[k]) for k in KEYS2)
        if got != want:
            bad += 1
            print(f'FAILED {names} (labels {labels}): {KEYS2} {got}, expected {want}')
    for names, want in CASES3:
        d = decide(names, True)
        got = (int(d['package']), int(d['libtests']))
        if got != want:
            bad += 1
            print(f'FAILED {names}: package, libtests {got}, expected {want}')
    for names, want in CASES4:
        if int(decide(names, True)['gamecode']) != want:
            bad += 1
            print(f'FAILED {names}: gamecode {int(decide(names, True)["gamecode"])}, expected {want}')
    if int(decide(['README.md'], False)['gamecode']) != 1 or int(decide(['README.md'], True)['gamecode']) != 0:
        bad += 1
        print('FAILED gamecode for the README lines the game tests read')
    # every file the game includes (include_str!, include_bytes!) is one `gamecode` names
    proto = ROOT / 'rust-prototype'
    for f in [proto / 'build.rs'] + [q for d in ('src', 'app', 'app-base', 'tests') for q in (proto / d).rglob('*.rs')]:
        for rel in re.findall(r'include_(?:str|bytes)!\("([^"$]+)"\)', f.read_text(encoding='utf-8')):
            full = (f.parent / rel).resolve()
            try:
                name = full.relative_to(ROOT).as_posix()
            except ValueError:
                continue
            if not re.match(GAMECODE, name) and name != 'README.md':
                bad += 1
                print(f'FAILED {f.relative_to(ROOT).as_posix()} includes {name}, which `gamecode` does not name')
    # the files the cases above name are what they are called: bin-only modules read from main.rs, the staged lists read from make_payload.py
    modules = bin_only_modules()
    if not {'field_screen', 'battle_director'} <= modules or 'engine' in modules:
        bad += 1
        print('FAILED the bin-only modules read from src/main.rs are not the ones the cases name')
    # a README line the tests read runs the importers' step too (its README checks are in it)
    if not decide(['README.md'], False)['importers'] or decide(['README.md'], True)['importers']:
        bad += 1
        print('FAILED the README lines the importers step reads')
    a = '# T\n\nx\n\nwords\n\n| Area | State |\n|---|---|\n| A | Done |\n\nmore\n'
    for edit, same in ((a.replace('words', 'other words'), True), (a.replace('Done', 'Not done'), False), (a.replace('# T', '# U'), False)):
        if (checked_lines(a) == checked_lines(edit)) != same:
            bad += 1
            print('FAILED checked_lines')
    print(f'what_changed: {len(CASES) + len(CASES2) + len(CASES3) + len(CASES4) + 5} cases, {bad} failed')
    return 1 if bad else 0


def git(*a):
    return subprocess.run(['git', *a], capture_output=True, check=True, encoding='utf-8').stdout


def main(base, head, labels=''):
    base = git('merge-base', base, head).strip()
    names = [n for n in git('diff', '--name-only', '--no-renames', base, head).split('\n') if n]
    same = True
    if 'README.md' in names:
        # git grep ends with 1 when it finds nothing; the known readers are always found.
        readers = {l.split(':', 1)[1] for l in git('grep', '-lE', READS_README, head, '--', '*.rs').split('\n') if l}
        new = readers - README_READERS
        same = not new and checked_lines(git('show', f'{base}:README.md')) == checked_lines(git('show', f'{head}:README.md'))
        print(f'the README changed; the lines the tests read: {"as they were" if same else "changed"}'
              + (f'; a reader not named in what_changed.py: {sorted(new)}' if new else ''), file=sys.stderr)
    print(f'{len(names)} files changed since {base}', file=sys.stderr)
    for k, v in decide(names, same, [l for l in labels.split(',') if l]).items():
        print(f'{k}={str(v).lower()}')


if __name__ == '__main__':
    sys.exit(test() if sys.argv[1:] == ['--test'] else main(*sys.argv[1:]))
