"""The one list of known faults and left-out features: docs/known-faults.json. Two readers are made from it:

  python -I tools/known_faults.py readme          the README's list for "What doesn't work yet?" (one bullet per entry with in_readme)
  python -I tools/known_faults.py notes           the release notes' "Known problems" section (faults and what is not built, grouped by kind)
  python -I tools/known_faults.py write-readme    puts the list into README.md between its heading and the release-notes line

The README and the release notes are never written from memory: tools/test_known_faults.py fails when the README lists something the file does
not, or the file's README entries are missing from the README. ASCII only in this file's own text.
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
FILE = ROOT / 'docs' / 'known-faults.json'
README = ROOT / 'README.md'
KINDS = ('fault', 'not-built', 'left-out')
KIND_TITLE = {'fault': 'Faults we know of', 'not-built': 'Not built yet'}
HEADING = "**What doesn't work yet?**"
TAIL = 'The [release notes](https://github.com/navyas321/firered-reforged-3d/releases/latest) list the rest.'
FORBIDDEN = ('BL-', 'BUG-', 'PR #', 'LG-', 'D-', 'MO-')   # no internal ids in public wording


def load():
    data = json.loads(FILE.read_text(encoding='utf-8'))
    faults = data['faults']
    seen = set()
    for f in faults:
        for key in ('id', 'area', 'sees', 'since', 'kind', 'in_readme'):
            if key not in f:
                raise SystemExit('known-faults.json: %s has no %s' % (f.get('id', f), key))
        if f['kind'] not in KINDS:
            raise SystemExit('known-faults.json: %s has kind %r, not one of %s' % (f['id'], f['kind'], KINDS))
        if f['id'] in seen:
            raise SystemExit('known-faults.json: id %s twice' % f['id'])
        seen.add(f['id'])
        if not isinstance(f['in_readme'], bool):
            raise SystemExit('known-faults.json: %s in_readme must be true or false' % f['id'])
        if any(m in f['sees'] or m in f['area'] for m in FORBIDDEN):
            raise SystemExit('known-faults.json: %s names an internal id; public wording only' % f['id'])
    return faults


def readme_lines(faults=None):
    faults = load() if faults is None else faults
    return ['- ' + f['sees'] for f in faults if f['in_readme']]


def notes_section(faults=None):
    faults = load() if faults is None else faults
    out = ['### Known problems', '']
    for kind in (k for k in KINDS if k != 'left-out'):   # owner 12-22: no page prints what is left out on purpose
        # (`mended`: closed on the line; the published `versions` still have it, the notes of the next one do not)
        rows = [f for f in faults if f['kind'] == kind and not f.get('mended')]
        if not rows:
            continue
        out.append('**%s:**' % KIND_TITLE[kind])
        out.append('')
        out.extend('- %s: %s' % (f['area'], f['sees']) for f in rows)
        out.append('')
    return '\n'.join(out).rstrip() + '\n'


def readme_block(text):
    """(lines, start, end): the list's part of the README, from its heading to the tail line. With no heading (an empty list
    leaves it out) start and end are both the tail line."""
    lines = text.split('\n')
    t = next((i for i, l in enumerate(lines) if l == TAIL), None)
    if t is None:
        raise SystemExit('README.md: the line "%s" is missing' % TAIL)
    h = lines.index(HEADING) if HEADING in lines[:t] else t
    return lines, h, t


def readme_listed(text):
    lines, a, b = readme_block(text)
    return [l for l in lines[a:b] if l.strip() and l != HEADING]


def readme_text(text, faults=None):
    """The README with its list made anew: heading and lines, or neither when the list is empty."""
    lines, a, b = readme_block(text)
    listed = readme_lines(faults)
    lines[a:b] = [HEADING, ''] + listed + [''] if listed else []
    return '\n'.join(lines)


def main(argv):
    cmd = argv[0] if argv else ''
    if cmd == 'readme':
        print('\n'.join(readme_lines()))
    elif cmd == 'notes':
        sys.stdout.write(notes_section())
    elif cmd == 'write-readme':
        README.write_text(readme_text(README.read_text(encoding='utf-8')), encoding='utf-8', newline='')
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
