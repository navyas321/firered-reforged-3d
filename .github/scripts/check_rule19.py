#!/usr/bin/env python3
"""Rule 19: a pull request that changes an importer must name the one real importer run it made.

An importer is anything under rust-prototype/tools/letsgo/ or installer/recipes.json (#486 broke the real Setup at 0.17.2
because no importer had run on a real file). Such a pull request's body needs a line starting "Rule 19:" that names the
run's log or folder (a path, or a name with a dot or a slash in it; "Rule 19: n/a" does not count).

  check_rule19.py --test                      the matcher's own test
  check_rule19.py BASE HEAD  (env PR_BODY)    exits 1 and says why when the rule is not met
"""
import os, re, subprocess, sys

WATCHED = ('rust-prototype/tools/letsgo/', 'installer/recipes.json')


def touches_importer(files):
    return any(f.replace(chr(92), '/').startswith(WATCHED) for f in files)


def rule19_ok(files, body):
    """True when no importer file changed, or the body has a "Rule 19:" line naming a log or folder."""
    if not touches_importer(files):
        return True
    for line in (body or '').splitlines():
        m = re.match(r'\s*(?:[-*]\s*)?Rule 19:\s*(.+)', line, re.I)
        if m and len(m.group(1).strip()) > 4 and re.search('[/' + chr(92) * 2 + ']|[A-Za-z0-9_][.][A-Za-z0-9_]', m.group(1)):
            return True
    return False


def test():
    imp, other = ['rust-prototype/tools/letsgo/import_x.py'], ['README.md']
    assert rule19_ok(other, '')
    assert rule19_ok(['installer/recipes.json'], 'Rule 19: ran once, log fb'+chr(92)+'c11.log') is True
    assert rule19_ok(imp, 'Summary\nRule 19: run in c11-setup/import.log\n')
    assert rule19_ok(imp, '- Rule 19: folder gym-run9/t')
    assert not rule19_ok(imp, '')
    assert not rule19_ok(imp, 'Rule 19: n/a')
    assert not rule19_ok(imp, 'I did Rule 19: ran it fine')
    assert not rule19_ok(['installer/recipes.json'], 'rule 19 done')
    print('check_rule19: matcher test ok')


if __name__ == '__main__':
    if sys.argv[1:] == ['--test']:
        test()
        sys.exit(0)
    base, head = sys.argv[1], sys.argv[2]
    files = subprocess.run(['git', 'diff', '--name-only', base, head], capture_output=True, text=True, check=True).stdout.split()
    if rule19_ok(files, os.environ.get('PR_BODY', '')):
        print('rule 19: ok')
        sys.exit(0)
    print('::error::This pull request changes an importer (rust-prototype/tools/letsgo/ or installer/recipes.json). Add a line '
          'starting "Rule 19:" to the pull request body that names the log or folder of the one real importer run, then re-run this check.')
    sys.exit(1)
