"""The repository is public: no tool in it names a folder of anyone's PC (`game_files.named` takes places from the environment)."""
import os
import re
import subprocess

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
A_HOME = re.compile(r'Users[\\/]')


def test_no_python_tool_names_a_home_folder():
    # (tracked files only: a clone may hold a toolchain of its own under tools)
    names = subprocess.run(['git', 'ls-files', '*.py'], cwd=TOOLS, capture_output=True, text=True, check=True).stdout.split()
    assert len(names) > 100, names[:5]
    hits = []
    for name in names:
        with open(os.path.join(TOOLS, name), encoding='utf-8', errors='replace') as f:
            hits += ['%s:%d' % (name, n) for n, line in enumerate(f, 1) if A_HOME.search(line)]
    assert not hits, hits
