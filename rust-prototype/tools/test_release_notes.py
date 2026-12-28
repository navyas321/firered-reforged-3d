"""Run: python -I tools/test_release_notes.py. The 1.0.0 bookkeeping (LAUNCH-v1 LV-7, LV-10): the notes say what the game is, and hold no
list of known problems; SUPPORT.md says where to report, what to attach and which versions get fixes; the issue
chooser has blank issues off and the line about game files."""
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import known_faults as kf

root = kf.ROOT
read = lambda p: (root / p).read_text(encoding='utf-8').replace('\r\n', '\n')
notes = read('.github/release/NOTES.md')
assert notes.startswith('## FireRed Reforged 3D '), 'the notes name the game in their title'
for heading in ('### What you need', '### Report a problem'):
    assert heading in notes, 'the notes lack %r' % heading
# No release page lists known problems: they are kept in docs/known-faults.json and worked on from there.
assert 'known problem' not in notes.lower(), 'the notes list known problems'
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
LAYOUT = ('## FireRed Reforged 3D ', '### Install', '### What you need', '### Update', '### Report a problem', "### What's new in ")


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


assert layout_problem('## FireRed Reforged 3D 1\n### Install\n### What you need\n### Update\n### Report a problem\n### What\'s new in 1\n') is None
assert 'out of order' in layout_problem('## FireRed Reforged 3D 1\n### Install\n### Update\n### What you need\n### Report a problem\n### What\'s new in 1\n'), 'Update before What you need'
assert 'no' in layout_problem('## FireRed Reforged 3D 1\n### What you need\n### Update\n### Report a problem\n### What\'s new in 1\n'), 'a page with no Install'
assert layout_problem(read('.github/release/NOTES.md')) is None, 'NOTES.md: ' + str(layout_problem(read('.github/release/NOTES.md')))


# The style of a release page (owner 12-21: future notes follow the new 1.3.1 page): every "What's new" change is ONE line (a bullet), starts with the result and
# not a bold lead, and stays short; every "Known problems" entry is one line too. The longest line of the 1.3.1 page is 50 words, so 55 is the limit for a
# change and 70 for a known problem (the longest there is 66). A group is a bold line on its own ("**Setup**"); nothing else in the section is bold at the start.
NEW_WORDS = 55


def section(text, heading):
    a = text.index('\n' + heading) + 1
    m = re.search(r'\n### ', text[a + 4:])
    return text[a:a + 4 + m.start()] if m else text[a:]


def headline_problem(text):
    """A page that lists a change has a headline after the heading's colon and a paragraph right under it."""
    lines = section(text, "### What's new in ").split('\n')
    rest = [line.strip() for line in lines[1:] if line.strip()]
    if not any(line.startswith('- ') for line in rest):
        return None
    if not re.fullmatch(r"### What's new in [^:]+: \S.*", lines[0].strip()):
        return "What's new has no headline after its colon: %r" % lines[0][:60]
    if rest[0].startswith(('- ', '**')):
        return "What's new has no paragraph under its heading"
    return None


def style_problem(text):
    for heading, limit in (("### What's new in ", NEW_WORDS),):
        first = True
        seen = set()
        for line in section(text, heading).split('\n')[1:]:
            if not line.strip():
                continue
            if first and not line.startswith(('- ', '**')):
                first = False
                continue                                    # the paragraph under the heading
            first = False
            if re.fullmatch(r'\*\*[^*]+\*\*:?', line.strip()):
                continue                                    # a group's title
            if line.startswith('- '):
                if line.strip() in seen:
                    return '%s: the same line twice: %r' % (heading.strip(), line[:60])
                seen.add(line.strip())
            if not line.startswith('- '):
                return '%s: a line that is not one bullet (a change or a problem is one line): %r' % (heading.strip(), line[:60])
            if heading.startswith("### What's new in") and line.startswith('- **'):
                return "%s: a bold lead on a change: %r" % (heading.strip(), line[:60])
            if len(line.split()) > limit:
                return '%s: a line of %d words, over %d: %r' % (heading.strip(), len(line.split()), limit, line[:60])
    return None


assert style_problem("x\n### What's new in 1\n\n**Setup**\n\n- One line.\n") is None
assert 'bold lead' in style_problem("x\n### What's new in 1\n\n- **Lead.** Text.\n\n### Known problems\n")
assert 'over' in style_problem("x\n### What's new in 1\n\n- " + 'word ' * 60 + "\n\n### Known problems\n")
assert 'not one bullet' in style_problem("x\n### What's new in 1\n\n- A line\n  that wraps.\n\n### Known problems\n")
# a merge that keeps both sides' lines (.gitattributes, union) can leave the same line twice
assert 'twice' in str(style_problem("x\n### What's new in 1\n\n- One.\n- Two.\n- One.\n"))
# The headline (owner 12-24, from 2.0.2 on): "### What's new in <version>: <what the release brings>", one short paragraph under it, then the groups.
HEAD = "x\n### What's new in 1: Caves look right\n\nThis release fixes the caves. The list below is everything that changed since 0.\n\n**Setup**\n\n- One line.\n"
assert style_problem(HEAD) is None, style_problem(HEAD)
assert headline_problem(HEAD) is None, headline_problem(HEAD)
assert 'headline' in headline_problem(HEAD.replace(': Caves look right', ''))
assert 'headline' in headline_problem(HEAD.replace(' Caves look right', ''))
assert 'paragraph' in headline_problem("x\n### What's new in 1: Caves look right\n\n**Setup**\n\n- One line.\n")
assert 'paragraph' in headline_problem("x\n### What's new in 1: Caves look right\n\n- One line.\n")
assert headline_problem("x\n### What's new in <version>\n\n### What you get\n") is None, 'the next notes, nothing listed yet'
assert 'not one bullet' in style_problem(HEAD.replace('- One line.', '- One line.\n\nA second paragraph.'))


def version_of(text):
    m = re.match(r'## FireRed Reforged 3D (\d+)\.(\d+)\.(\d+) ', text)
    return tuple(int(n) for n in m.groups()) if m else None


if (version_of(notes) or (0,)) >= (2, 0, 2):
    assert headline_problem(notes) is None, 'NOTES.md: ' + str(headline_problem(notes))
for name in ('NOTES.md',):
    assert style_problem(read('.github/release/' + name)) is None, name + ': ' + str(style_problem(read('.github/release/' + name)))


# No "What's coming" part, in the notes or the README (owner 12-22 20:25: "Let's just remove this section if it doesn't add anything meaningful").
for name in ('README.md', '.github/release/NOTES.md', '.github/release/NOTES-NEXT.md'):
    if (root / name).exists():
        assert "what's coming" not in read(name).lower(), name + " has no What's coming part"
for name in ('.github/release/NOTES.md', '.github/release/NOTES-NEXT.md'):
    if (root / name).exists():
        assert '### what you get' not in read(name).lower(), name + ': a release page has no part that lists the whole game again'

if (root / '.github/release/NOTES-NEXT.md').exists():
    nxt = read('.github/release/NOTES-NEXT.md')
    assert nxt.startswith('## FireRed Reforged 3D <version> for Windows'), 'the next notes name <version> in their title'
    assert "### What's new in <version>" in nxt and '{MORE}' not in nxt, 'the next notes have their What\'s new section'
    for heading in ('### Install', '### What you need', '### Update', '### Report a problem'):
        assert heading in nxt, 'the next notes lack %r' % heading
    assert layout_problem(nxt) is None, layout_problem(nxt)
    assert style_problem(nxt) is None, style_problem(nxt)
    assert headline_problem(nxt) is None, headline_problem(nxt)
    assert 'known problem' not in nxt.lower(), 'the next notes list known problems'
    assert not re.search(r'\b(BL|BUG|LG|D|MO)-\d|PR #|#\d{4}\b', nxt), 'the next notes name an internal id or a PR number'
