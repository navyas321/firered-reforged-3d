"""The README and the release notes follow docs/known-faults.json (the one list of known faults).
Run: python -I tools/test_known_faults.py. Fails when:
  - the README's "What doesn't work yet?" list has a line the file does not have (or lacks one the file marks in_readme);
  - the notes' section would be empty, or a line of the file names an internal id;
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
assert notes.startswith('### Known problems') and all(f['sees'] in notes for f in faults), 'the notes section leaves an entry out'
assert len(faults) >= 30 and {f['kind'] for f in faults} == set(kf.KINDS), 'the list is seeded from every group'
print('known faults: %d entries, %d in the README' % (len(faults), len(want)))
