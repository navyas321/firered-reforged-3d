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
LAYOUT = ('## FireRed Reforged 3D ', '### Install', '### What you need', '### Update', '### Report a problem', "### What's new in ", '### What you get',
          '### Known problems', "### What's coming")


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


assert layout_problem('## FireRed Reforged 3D 1\n### Install\n### What you need\n### Update\n### Report a problem\n### What\'s new in 1\n### What you get\n### Known problems\n### What\'s coming\n') is None
assert 'out of order' in layout_problem('## FireRed Reforged 3D 1\n### Install\n### Update\n### What you need\n### Report a problem\n### What\'s new in 1\n### What you get\n### Known problems\n### What\'s coming\n'), 'Update before What you need'
assert 'no' in layout_problem('## FireRed Reforged 3D 1\n### What you need\n### Update\n### Report a problem\n### What\'s new in 1\n### What you get\n### Known problems\n### What\'s coming\n'), 'a page with no Install'
assert 'out of order' in layout_problem('## FireRed Reforged 3D 1\n### Install\n### What you need\n### Update\n### Report a problem\n### What you get\n### What\'s new in 1\n### Known problems\n### What\'s coming\n'), 'What you get above What\'s new (owner 12-22: it stands under it)'
assert layout_problem(read('.github/release/NOTES.md')) is None, 'NOTES.md: ' + str(layout_problem(read('.github/release/NOTES.md')))


# The style of a release page (owner 12-21: future notes follow the new 1.3.1 page): every "What's new" change is ONE line (a bullet), starts with the result and
# not a bold lead, and stays short; every "Known problems" entry is one line too. The longest line of the 1.3.1 page is 50 words, so 55 is the limit for a
# change and 70 for a known problem (the longest there is 66). A group is a bold line on its own ("**Setup**"); nothing else in the section is bold at the start.
NEW_WORDS = 55
PROBLEM_WORDS = 70


def section(text, heading):
    a = text.index('\n' + heading) + 1
    m = re.search(r'\n### ', text[a + 4:])
    return text[a:a + 4 + m.start()] if m else text[a:]


def style_problem(text):
    for heading, limit in (("### What's new in ", NEW_WORDS), ('### Known problems', PROBLEM_WORDS), ("### What's coming", NEW_WORDS)):
        for line in section(text, heading).split('\n')[1:]:
            if not line.strip():
                continue
            if re.fullmatch(r'\*\*[^*]+\*\*:?', line.strip()):
                continue                                    # a group's title
            if not line.startswith('- '):
                return '%s: a line that is not one bullet (a change or a problem is one line): %r' % (heading.strip(), line[:60])
            if heading.startswith("### What's new in") and line.startswith('- **'):
                return "%s: a bold lead on a change: %r" % (heading.strip(), line[:60])
            if len(line.split()) > limit:
                return '%s: a line of %d words, over %d: %r' % (heading.strip(), len(line.split()), limit, line[:60])
    return None


assert style_problem("x\n### What's new in 1\n\n**Setup**\n\n- One line.\n\n### Known problems\n\n- Maps: one line.\n\n### What's coming\n") is None
assert 'bold lead' in style_problem("x\n### What's new in 1\n\n- **Lead.** Text.\n\n### Known problems\n\n### What's coming\n")
assert 'over' in style_problem("x\n### What's new in 1\n\n- " + 'word ' * 60 + "\n\n### Known problems\n\n### What's coming\n")
assert 'not one bullet' in style_problem("x\n### What's new in 1\n\n- A line\n  that wraps.\n\n### Known problems\n\n### What's coming\n")
for name in ('NOTES.md', 'NOTES-1.3.1.md'):
    assert style_problem(read('.github/release/' + name)) is None, name + ': ' + str(style_problem(read('.github/release/' + name)))


# The last section is "What's coming": the README's two coming lines word for word (owner 12-21: the old last section named things that are not planned), and no
# line about fix releases (owner 12-22: "No need to include this para in release changelog").
def readme_coming():
    text = read('README.md')
    a = text.index("## What's new and what's coming")
    b = text.index('\n## ', a + 4)
    return [l for l in text[a:b].split('\n') if l.startswith('- ')]


def coming_problem(text):
    bullets = [l for l in section(text, "### What's coming").split('\n') if l.startswith('- ')]
    if any('fix releases' in b.lower() for b in bullets):
        return "What's coming: no line about fix releases"
    if bullets != readme_coming():
        return "What's coming: the two feature lines are not the README's two coming lines word for word"
    return None


assert len(readme_coming()) == 2, 'the README has two coming lines'
assert coming_problem("x\n### What's coming\n\n" + '\n'.join(readme_coming()) + '\n') is None
assert 'no line about fix releases' in coming_problem("x\n### What's coming\n\n- **Fix releases** keep going until every known problem is fixed.\n" + '\n'.join(readme_coming()) + '\n')
assert 'word for word' in coming_problem("x\n### What's coming\n\n- one\n- two\n")
for name in ('NOTES.md', 'NOTES-1.3.1.md'):
    assert coming_problem(read('.github/release/' + name)) is None, name + ': ' + str(coming_problem(read('.github/release/' + name)))

if (root / '.github/release/NOTES-NEXT.md').exists():
    nxt = read('.github/release/NOTES-NEXT.md')
    assert nxt.startswith('## FireRed Reforged 3D <version> for Windows'), 'the next notes name <version> in their title'
    assert "### What's new in <version>" in nxt and '{MORE}' not in nxt, 'the next notes have their What\'s new section'
    for heading in ('### Install', '### What you need', '### Update', '### Report a problem', '### What you get', '### Known problems', "### What's coming"):
        assert heading in nxt, 'the next notes lack %r' % heading
    assert layout_problem(nxt) is None, layout_problem(nxt)
    assert style_problem(nxt) is None, style_problem(nxt)
    assert coming_problem(nxt) is None, coming_problem(nxt)
    assert kf.notes_section().rstrip('\n') in nxt, 'the next notes\' Known problems differs from docs/known-faults.json'
    assert not re.search(r'\b(BL|BUG|LG|D|MO)-\d|PR #|#\d{4}\b', nxt), 'the next notes name an internal id or a PR number'
