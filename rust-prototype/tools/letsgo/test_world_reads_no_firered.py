"""2.0.0 wave 0: the world's code reads no FireRed file. The reader is run whole in a process of its own that writes down every file
opened and every module loaded from the importer: nothing but the Let's Go folder, what it writes, Python's own files and the world's
own code may be among them."""
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import test_world_spots  # noqa: E402  (its made-up Let's Go folder)

# the importer's files the world may run: the pack reader reads Let's Go's packs and nothing else, and par.py only spreads the rooms'
# furniture over worker processes (it opens no file of the game's). The rest read a zone's model for its sea rocks and its terraces
# (world/searocks.py, world/terrace.py): converters of Let's Go's own files, none of FireRed's.
ALLOWED = {'gfpak.py', 'par.py', 'bntx.py', 'gf2glb.py', 'gfbmdl.py', 'mips.py', 'scenery_kinds.py', 'step_clock.py', 'tree_crowns.py'}
NAMES_OF_FIRERED = ('world.json', 'game-data', 'firered_rom', 'fr3d_rom', '.gba', 'pokefirered', 'data/maps', 'actors.json')

WATCH = r'''
import json, os, sys
opened = []
sys.addaudithook(lambda event, args: event in ('open', 'glob.glob', 'os.listdir', 'os.scandir') and args and isinstance(args[0], str)
                 and opened.append(args[0]))
sys.path.insert(0, sys.argv[1])
exec(sys.argv[2])
here = os.path.normcase(os.path.abspath(sys.argv[1]))
loaded = [os.path.abspath(m.__file__) for m in list(sys.modules.values()) if getattr(m, '__file__', None)]
print(json.dumps([sorted(set(opened)), [m for m in loaded if os.path.normcase(m).startswith(here)]]))
'''


def watched(code, *args):
    run = subprocess.run([sys.executable, '-B', '-c', WATCH, HERE, code, *args], capture_output=True, text=True)
    assert run.returncode == 0, run.stderr
    return json.loads(run.stdout.splitlines()[-1])


def under(path, *folders):
    p = os.path.normcase(os.path.abspath(path))
    return any(p == f or p.startswith(f + os.sep) for f in (os.path.normcase(os.path.abspath(x)) for x in folders))


def strays(opened, *folders):
    """The files opened that are neither under `folders`, nor Python's own, nor the world's own code."""
    python = [sys.prefix, sys.base_prefix] + [p for p in sys.path if 'site-packages' in p]
    code = [os.path.join(HERE, 'world'), os.path.join(HERE, '__pycache__')] + [os.path.join(HERE, a) for a in ALLOWED]
    return [p for p in opened if not under(p, *folders, *python, *code) and os.path.abspath(p) != HERE]


def test_the_whole_reading_opens_only_lets_gos_files_and_what_it_writes(tmp_path):
    root = test_world_spots.made(tmp_path)
    out = str(tmp_path / 'out')
    opened, loaded = watched("from world import read\nread.make(sys.argv[3], sys.argv[4], ['town', 'indoor'], say=lambda m: None, start='indoor')",
                             root, out)
    assert any(under(p, root) for p in opened), 'the watch sees the files the reader opens'
    assert strays(opened, root, out) == []
    others = sorted(os.path.relpath(m, HERE) for m in loaded if not under(m, os.path.join(HERE, 'world')))
    assert others == sorted(ALLOWED), 'the world runs no other code of the importer'


def test_the_watch_tells_a_file_from_elsewhere(tmp_path):
    other = tmp_path / 'made-firered'
    other.mkdir()
    (other / 'world.json').write_text('{}')
    opened, _ = watched("open(sys.argv[3]).read()", str(other / 'world.json'))
    assert strays(opened, str(tmp_path / 'lg')) == [str(other / 'world.json')]


def names_of_firered(text):
    """The names of FireRed's files `text` holds. A hyphen before one makes it the end of a longer name of ours (`w1-whole-world.json`)."""
    return [n for n in NAMES_OF_FIRERED if re.search('(?<!-)' + re.escape(n), text.lower())]


def test_a_longer_name_of_ours_is_not_firereds_and_firereds_own_is():
    assert names_of_firered("read(ROWS, 'w1-whole-world.json')") == []
    assert names_of_firered("open('data/World.json'); open(x + '.gba')") == ['world.json', '.gba']


def test_the_worlds_code_names_no_firered_file():
    found = []
    folder = os.path.join(HERE, 'world')
    for name in sorted(os.listdir(folder)):
        if name.endswith('.py'):
            with open(os.path.join(folder, name), encoding='utf-8') as f:
                found += [(name, n) for n in names_of_firered(f.read())]
    assert found == []
