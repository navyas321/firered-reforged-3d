"""The README and the release notes follow docs/known-faults.json (the one list of known faults).
Run: python -I tools/test_known_faults.py. Fails when:
  - the README's "What doesn't work yet?" list has a line the file does not have (or lacks one the file marks in_readme);
  - the notes' section would be empty or print the left-out entries, or a line of the file names an internal id;
  - an id is used twice or a kind is not fault, not-built or left-out (known_faults.load).
"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import known_faults as kf

faults = kf.load()
text = kf.README.read_text(encoding='utf-8')
listed = kf.readme_listed(text)
want = kf.readme_lines(faults)
known = {'- ' + f['sees'] for f in faults}
extra = [l for l in listed if l not in known]
assert not extra, 'the README lists something known-faults.json does not: %r' % extra
assert listed == want, 'the README list differs from the file (run: python -I tools/known_faults.py write-readme)\nREADME: %r\nfile:   %r' % (listed, want)
notes = kf.notes_section(faults)
assert notes.startswith('### Known problems') and all(f['sees'] in notes for f in faults if f['kind'] != 'left-out' and not f.get('mended')), 'the notes section leaves an entry out'
# an entry closed on the line stays in the file for the published versions that have it, and is no known problem of the next notes
closed = [{'kind': 'fault', 'area': 'Battle', 'sees': 'A mended one.', 'mended': True}, {'kind': 'fault', 'area': 'Maps', 'sees': 'An open one.'}]
assert 'A mended one.' not in kf.notes_section(closed) and 'An open one.' in kf.notes_section(closed), 'the notes print what is mended'
# owner 12-22: the release pages have no "left out on purpose" section; the entries stay in the file (README, the report form)
assert 'Left out' not in notes and not any(f['sees'] in notes for f in faults if f['kind'] == 'left-out'), 'the notes print what is left out on purpose'
# The owner's rule: an entry stays only while it is being fixed or the owner has approved it, so the list shrinks as faults are
# fixed and a group can empty: no count or group is required, only that the notes have something to say.
# an empty README list leaves the heading out, and it comes back with the first line
empty = kf.readme_text(text, [])
assert kf.HEADING not in empty.split('\n') and kf.TAIL in empty.split('\n') and kf.readme_listed(empty) == [], 'an empty list keeps a heading'
assert kf.readme_text(empty, []) == empty, 'writing the empty list twice changes the README'
one = [{'sees': 'A line.', 'in_readme': True}]
back = kf.readme_text(empty, one)
assert kf.HEADING in back.split('\n') and kf.readme_listed(back) == ['- A line.'], 'the heading does not come back'
assert kf.readme_text(back, one) == back and kf.readme_text(back, []) == empty, 'the list is not written the same way twice'
assert faults, 'the list is empty: the notes section and the README list would say nothing'
print('known faults: %d entries, %d in the README' % (len(faults), len(want)))
