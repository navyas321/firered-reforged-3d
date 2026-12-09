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
# The importers that WRITE data/ in make_data.ps1's private copy of the tree, or read the tree they are run in (Setup's own importers
# take the folder given them), keep their own data/ folder.
OWN_DATA = {'import_world.py', 'import_actors.py', 'import_art.py', 'import_intro.py', 'gen_master_scenes.py', 'place_masters.py',
            'import_letsgo_rooms.py'}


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


def test_no_python_tool_reads_the_trees_world_json_by_hand():
    by_hand = re.compile(r"""['"]data['"]\s*,\s*['"](world|world-report)\.json['"]|['"]data/(world|world-report)\.json['"]""")
    found = []
    for folder in (TOOLS, HERE):
        for name in sorted(os.listdir(folder)):
            if not name.endswith('.py') or name in OWN_DATA or name == 'test_game_data.py':
                continue
            for n, line in enumerate(open(os.path.join(folder, name), encoding='utf-8'), 1):
                if by_hand.search(line) and not line.lstrip().startswith('#'):
                    found.append('%s:%d: %s' % (name, n, line.strip()[:100]))
    assert not found, 'read the made data through game_data.data_file: ' + '; '.join(found)


if __name__ == '__main__':
    for f in (test_the_folder_fr3d_game_data_names_is_the_one_read, test_with_nothing_set_or_an_empty_setting_it_is_the_trees_data_folder,
              test_no_python_tool_reads_the_trees_world_json_by_hand):
        f()
    print('ok')
