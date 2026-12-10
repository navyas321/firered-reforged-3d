"""A tool reads the game's made data from the one data set (game_data.data_file: FR3D_GAME_DATA's folder when it is set, else the tree's
data/), so a stale ignored data/world.json in a tree never drifts from CI (#693). usage: python test_game_data.py (or pytest)."""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import game_data  # noqa: E402
import make_room_rows  # noqa: E402
import register_areas  # noqa: E402

TOOLS = os.path.dirname(HERE)
PROTO = os.path.dirname(TOOLS)
# make_data.ps1's own steps read and write the data/ of the private copy of the tree they run in (an old FR3D_GAME_DATA in the
# environment must never reach them), and tools/letsgo_released is the importer exactly as a release shipped it (it is not edited).
OWN_DATA = {('tools', 'import_world'), ('tools', 'import_actors'), ('tools', 'import_art'), ('tools', 'import_core'),
            ('tools', 'import_field'), ('tools', 'import_trainer_tower'),
            ('letsgo_released', 'import_letsgo_field')}
# The steps that MAKE modern.json, battle_all.json, braille.json and encounters.json: only their WRITES of those files are their own (a line
# that writes the file); a READ added there is checked like any tool's. The one read allowed is import_modern's input, the battle_all.json
# the step before it made in the same private copy of the tree (make_data.ps1 runs them in order).
WRITES_ONLY = {('tools', 'import_modern'), ('tools', 'import_battle_all'), ('tools', 'import_braille'), ('tools', 'import_encounters')}
OWN_READS = {('import_modern', "battle_all = Path(args[1] or here / 'data/battle_all.json')")}


def writes(line):
    return '.write_text(' in line or '.write_bytes(' in line or re.search(r"""open\([^)]*['"]w[b]?['"]""", line) is not None


def with_setting(value, call):
    old = os.environ.pop('FR3D_GAME_DATA', None)
    try:
        if value is not None:
            os.environ['FR3D_GAME_DATA'] = value
        return call()
    finally:
        os.environ.pop('FR3D_GAME_DATA', None)
        if old is not None:
            os.environ['FR3D_GAME_DATA'] = old


def test_the_folder_fr3d_game_data_names_is_the_one_read():
    folder = os.path.join(PROTO, 'somewhere')
    assert with_setting(folder, lambda: game_data.data_file('world.json', PROTO)) == os.path.join(folder, 'world.json')
    assert with_setting(folder, register_areas.world_path) == os.path.join(folder, 'world.json')
    assert with_setting(folder, make_room_rows.world_path) == os.path.join(folder, 'world.json')


def test_with_nothing_set_or_an_empty_setting_it_is_the_trees_data_folder():
    want = os.path.join(PROTO, 'data', 'world.json')
    for value in (None, ''):
        assert with_setting(value, lambda: game_data.data_file('world.json', PROTO)) == want
        assert os.path.normpath(with_setting(value, register_areas.world_path)) == os.path.normpath(want)
        assert os.path.normpath(with_setting(value, make_room_rows.world_path)) == os.path.normpath(want)


def test_no_python_tool_reads_the_trees_made_data_by_hand():
    names = r'(world|world-report|actors|core|field|trainer_tower|modern|battle_all|encounters|braille)'
    by_hand = re.compile(r"""['"]data['"]\s*[,/]\s*['"]""" + names + r"""\.json['"]|['"]data/""" + names + r"""\.json['"]""")
    found = []
    for folder in (TOOLS, HERE, os.path.join(TOOLS, 'letsgo_released'), os.path.join(os.path.dirname(PROTO), 'installer')):
        for name in sorted(os.listdir(folder)):
            if not name.endswith('.py') or (os.path.basename(folder), name[:-3]) in OWN_DATA or name == 'test_game_data.py':
                continue
            for n, line in enumerate(open(os.path.join(folder, name), encoding='utf-8'), 1):
                # (a path under the installer's STAGE folder is the payload being built, not the tree's data)
                if (os.path.basename(folder), name[:-3]) in WRITES_ONLY and (writes(line) or (name[:-3], line.strip()) in OWN_READS):
                    continue
                if by_hand.search(line) and not line.lstrip().startswith('#') and 'STAGE /' not in line:
                    found.append('%s/%s:%d: %s' % (os.path.basename(folder), name, n, line.strip()[:100]))
    assert not found, 'read the made data through game_data.data_file: ' + '; '.join(found)


if __name__ == '__main__':
    for f in (test_the_folder_fr3d_game_data_names_is_the_one_read, test_with_nothing_set_or_an_empty_setting_it_is_the_trees_data_folder,
              test_no_python_tool_reads_the_trees_made_data_by_hand):
        f()
    print('ok')
