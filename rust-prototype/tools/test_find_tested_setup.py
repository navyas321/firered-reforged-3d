"""The tag run publishes the tested Setup (.github/release/find-tested-setup.ps1): which release candidate run counts as the tag commit's.
The script is run whole, with gh replaced by a function that answers from made-up commits and trees."""
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / '.github' / 'release' / 'find-tested-setup.ps1'
SHELL = shutil.which('pwsh') or shutil.which('powershell')

STUB = r'''
$made = Get-Content -Raw $env:MADE | ConvertFrom-Json
function global:gh {
    $path = [string] $args[1]
    if ($path -like '*/git/commits/*') { return (@{ tree = @{ sha = $made.commits.($path.Split('/')[-1]) } } | ConvertTo-Json) }
    if ($path -like '*/git/trees/*') {
        $tree = $path.Split('/')[-1].Split('?')[0]
        $files = @($made.trees.$tree.PSObject.Properties | ForEach-Object { @{ path = $_.Name; mode = '100644'; type = 'blob'; sha = $_.Value } })
        return (@{ truncated = $false; tree = $files } | ConvertTo-Json -Depth 4)
    }
    return (@{ workflow_runs = @($made.runs) } | ConvertTo-Json -Depth 4)
}
& $env:SCRIPT -Repo o/r -Sha tag -Version 9.9.9
'''

FILES = {'VERSION': 'v', 'rust-prototype/src/main.rs': 'm', 'installer/src/ui.rs': 'u', 'README.md': 'r', 'docs/screenshots/card.jpg': 'p',
         'LICENSE': 'l', '.github/workflows/build.yml': 'w'}


@unittest.skipUnless(SHELL, 'no PowerShell')
class TestedSetup(unittest.TestCase):
    def found(self, tag, *candidates):
        """The run the script names for a tag of files `tag`, the candidates' files newest first, run ids 1, 2 and on."""
        made = {'commits': {}, 'trees': {}, 'runs': []}
        for commit, files in [('tag', tag)] + [('c%d' % i, files) for i, files in enumerate(candidates, 1)]:
            sha = hashlib.sha1(json.dumps(files, sort_keys=True).encode()).hexdigest()      # a tree's name is its files, as git's is
            made['commits'][commit], made['trees'][sha] = sha, files
        for i in range(1, len(candidates) + 1):
            made['runs'].append({'id': i, 'head_sha': 'c%d' % i})
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / 'made.json').write_text(json.dumps(made))
            (Path(tmp) / 'stub.ps1').write_text(STUB)
            out = subprocess.run([SHELL, '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', str(Path(tmp) / 'stub.ps1')], capture_output=True,
                                 text=True, env=dict(os.environ, MADE=str(Path(tmp) / 'made.json'), SCRIPT=str(SCRIPT)))
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        return next(line for line in out.stdout.splitlines() if line.startswith('run='))[4:]

    def test_the_same_files_are_found(self):
        self.assertEqual(self.found(FILES, FILES), '1')

    def test_a_tag_that_differs_only_in_files_setup_never_holds_is_the_tested_one(self):
        tag = dict(FILES, **{'docs/screenshots/card.jpg': 'p2', 'README.md': 'r2', 'SUPPORT.md': 'new', '.github/release/NOTES.md': 'n'})
        self.assertEqual(self.found(tag, FILES), '1')

    def test_a_tag_with_another_source_file_is_not(self):
        for path in ('rust-prototype/src/main.rs', 'installer/src/ui.rs', 'LICENSE', '.github/workflows/build.yml', 'VERSION', 'docs.txt'):
            self.assertEqual(self.found(dict(FILES, **{path: 'changed', 'README.md': 'r2'}), FILES), '', path)
        self.assertEqual(self.found({k: v for k, v in FILES.items() if k != 'installer/src/ui.rs'}, FILES), '', 'a file removed')

    def test_the_newest_candidate_that_fits_is_taken(self):
        self.assertEqual(self.found(FILES, dict(FILES, VERSION='x'), dict(FILES, **{'README.md': 'old'}), FILES), '2')


if __name__ == '__main__':
    unittest.main()
