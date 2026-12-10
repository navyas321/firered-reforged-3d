"""What an everyday pull request's check must run (build.yml's "decide" job asks; the table of cases is below).

usage: what_changed.py <from> <head>   prints build=, game=, setup=, package=, tools=, shaders= lines for $GITHUB_OUTPUT
       what_changed.py --test          runs the table of cases (no git)

The comparison is from the commit the branch was CUT at (the merge base), never from the base's newest commit: compared
with the newest one, everything merged into the base since then counted as this branch's change (pull request #312 changed
the README and one picture, and the smoke runner's and the machine lock's tests ran because 0.10.6's notes had gone into
main meanwhile).
"""
import re, subprocess, sys

# Every file whose tests read the README, and the README's lines they read. A README change that leaves these lines as
# they are cannot change any test, so it needs no build. A new reader that is not named here makes every README change
# build (readers() finds it), so this list cannot go stale unseen.
README_READERS = {'installer/src/ui.rs', 'rust-prototype/src/gamepad.rs', 'rust-prototype/tests/readme_facts.rs'}
PLAY_TEST_FILES = {'rust-prototype/playtest-route.json', 'rust-prototype/playtest-results.json'}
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


def decide(names, readme_same):
    """names: the files changed. readme_same: the README's checked lines are as they were."""
    words = lambda n: n.endswith('.md') or (n.startswith('docs/') and n != 'docs/how-far-you-can-go.json')
    code = [n for n in names if not words(n)]
    readme = 'README.md' in names and not readme_same
    ours = [n for n in code if n != 'docs/how-far-you-can-go.json']
    workflow = any(re.match(r'\.github/(workflows|scripts)/', n) for n in code)
    # The whole Setup file (game exe, packaging, install smoke): what it ships or builds from, except Setup's own sources,
    # whose tests and build say enough for an everyday change (the release's check always packages).
    own = [n for n in code if re.match(r'installer/(src/|assets/|build\.rs$|Cargo\.(toml|lock)$)', n)]
    # playtest-route.json is the play test's own table and playtest-results.json its result (read by tests/readme_facts.rs);
    # Setup ships neither.
    beside = [n for n in ours if n.startswith('rust-prototype/') and n not in PLAY_TEST_FILES and not re.match(r'rust-prototype/(src|tests|app-base/src)/', n)]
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
    return {'build': build, 'game': game, 'setup': setup, 'package': package, 'tools': tools, 'shaders': shaders}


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
    (['rust-prototype/tools/pc-lock.ps1'], True, (1, 1, 1, 1, 1, 0)),  # the smoke runner or the machine lock
    (['rust-prototype/tools/playtest.ps1'], True, (1, 1, 1, 1, 1, 0)),  # the play test runner
    (['rust-prototype/tools/tour-plan.ps1'], True, (1, 1, 1, 1, 1, 0)),  # the tour's plan, its own test
    (['rust-prototype/tools/run-slow-tests.ps1'], True, (1, 1, 1, 1, 1, 0)),  # the slow tests' runner: its own test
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


def test():
    bad = 0
    for names, same, want in CASES:
        got = tuple(int(v) for v in decide(names, same).values())
        if got != want:
            bad += 1
            print(f'FAILED {names} (README lines as they were: {same}): {got}, expected {want}')
    a = '# T\n\nx\n\nwords\n\n| Area | State |\n|---|---|\n| A | Done |\n\nmore\n'
    for edit, same in ((a.replace('words', 'other words'), True), (a.replace('Done', 'Not done'), False), (a.replace('# T', '# U'), False)):
        if (checked_lines(a) == checked_lines(edit)) != same:
            bad += 1
            print('FAILED checked_lines')
    print(f'what_changed: {len(CASES) + 3} cases, {bad} failed')
    return 1 if bad else 0


def git(*a):
    return subprocess.run(['git', *a], capture_output=True, check=True, encoding='utf-8').stdout


def main(base, head):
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
    for k, v in decide(names, same).items():
        print(f'{k}={str(v).lower()}')


if __name__ == '__main__':
    sys.exit(test() if sys.argv[1:] == ['--test'] else main(*sys.argv[1:]))
