"""Run: python -I tools/test_release_notes.py. The 1.0.0 bookkeeping (LAUNCH-v1 LV-7, LV-10): the notes say what the game is, not what changed, and hold the
known problems exactly as docs/known-faults.json makes them; SUPPORT.md says where to report, what to attach and which versions get fixes; the issue
chooser has blank issues off and the line about game files."""
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import known_faults as kf

root = kf.ROOT
read = lambda p: (root / p).read_text(encoding='utf-8').replace('\r\n', '\n')
notes = read('.github/release/NOTES-1.0.0.md')
assert notes.startswith('## FireRed Reforged 3D 1.0.0 for Windows'), 'the notes are the 1.0.0 notes'
for heading in ('### What you need', '### Known problems', '### Report a problem', '### What comes in 1.x'):
    assert heading in notes, 'the notes lack %r' % heading
# The list of known faults is the live one (docs/known-faults.json): it is held by the notes of the version being made (.github/release/NOTES.md), not by the
# released 1.0.0 notes, which keep the list as it was published (FREE PLAY's entry left the list with FREE PLAY, 1.2.0).
live = read('.github/release/NOTES.md')
assert kf.notes_section().rstrip('\n') in live, 'Known problems differs from docs/known-faults.json (python -I tools/known_faults.py notes)'
assert not re.search(r"^#+ (What's new|Changes|Changelog)", notes, re.M), 'the 1.0.0 notes are not a change list (LV-7)'
assert not re.search(r'\b(BL|BUG|LG|D|MO)-\d|PR #', notes), 'the notes name an internal id'
assert 'CHANGELOG' not in notes
for text in ('F8', 'SUPPORT.md', 'Report a problem'):
    assert text in notes, 'the notes lack %r' % text

support = read('SUPPORT.md')
for text in ('crash-log.txt', 'Only the newest stable version gets fixes', 'Requests for game files are closed without answer.', 'Issues'):
    assert text in support, 'SUPPORT.md lacks %r' % text
assert not re.search(r'@\w+\.\w+|discord', support, re.I), 'SUPPORT.md names an e-mail address or a chat server (LAUNCH-v1 Q5)'

config = read('.github/ISSUE_TEMPLATE/config.yml')
assert 'blank_issues_enabled: false' in config and 'Requests for game files are closed without answer.' in config, 'the issue chooser (LV-10)'
assert (root / '.github/ISSUE_TEMPLATE/problem.yml').exists() and len(list((root / '.github/ISSUE_TEMPLATE').glob('*.yml'))) == 2, 'one form and the chooser, no other template (LV-10)'
print('release notes and support: ok')

# The next release's notes (.github/release/NOTES-NEXT.md): the version is the owner's, so the file holds the placeholder <version> and is renamed to
# NOTES-<version>.md at the cut (tools/release.sh cut does it, through tools/notes-next-to-version.sh, and publishes the whole NOTES-<version>.md over NOTES.md). It keeps
# the form of the last notes. After the cut the file is gone and this part has nothing to read: the release's own notes are then NOTES.md, checked above.
# The layout of a release page (design: the nine parts, always in this order): the title, then these headings. A page that puts them in another order drifts back to the
# old layout unnoticed (the 1.3.1 page was rewritten for it); `layout_problem` names the first heading that is out of place, or None.
LAYOUT = ('## FireRed Reforged 3D ', '### Install', '### What you need', '### Update', '### Report a problem', '### What you get', "### What's new in ",
          '### Known problems', '### What comes in 1.x')


def layout_problem(text):
    at = -1
    for heading in LAYOUT:
        i = text.find('\n' + heading) if heading != LAYOUT[0] else (0 if text.startswith(heading) else -1)
        if i < 0:
            return 'the page has no %r' % heading.strip()
        if i <= at:
            return '%r is out of order: the layout is %s' % (heading.strip(), ', '.join(h.strip() for h in LAYOUT[1:]))
        at = i
    return None


assert layout_problem('## FireRed Reforged 3D 1\n### Install\n### What you need\n### Update\n### Report a problem\n### What you get\n### What\'s new in 1\n### Known problems\n### What comes in 1.x\n') is None
assert 'out of order' in layout_problem('## FireRed Reforged 3D 1\n### Install\n### Update\n### What you need\n### Report a problem\n### What you get\n### What\'s new in 1\n### Known problems\n### What comes in 1.x\n'), 'Update before What you need'
assert 'no' in layout_problem('## FireRed Reforged 3D 1\n### What you need\n### Update\n### Report a problem\n### What you get\n### What\'s new in 1\n### Known problems\n### What comes in 1.x\n'), 'a page with no Install'

if (root / '.github/release/NOTES-NEXT.md').exists():
    nxt = read('.github/release/NOTES-NEXT.md')
    assert nxt.startswith('## FireRed Reforged 3D <version> for Windows'), 'the next notes name <version> in their title'
    assert "### What's new in <version>" in nxt and '{MORE}' not in nxt, 'the next notes have their What\'s new section'
    for heading in ('### Install', '### What you need', '### Update', '### Report a problem', '### What you get', '### Known problems', '### What comes in 1.x'):
        assert heading in nxt, 'the next notes lack %r' % heading
    assert layout_problem(nxt) is None, layout_problem(nxt)
    assert kf.notes_section().rstrip('\n') in nxt, 'the next notes\' Known problems differs from docs/known-faults.json'
    assert not re.search(r'\b(BL|BUG|LG|D|MO)-\d|PR #|#\d{4}\b', nxt), 'the next notes name an internal id or a PR number'
