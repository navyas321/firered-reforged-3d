"""Run: python -I tools/test_needs_readme.py. The README's "What you need" follows docs/needs.json, and the file holds numbers only."""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import needs_readme as nr

needs = nr.check()
raw = nr.NEEDS.read_text(encoding='utf-8')
# Numbers only: no PC, owner, path or host detail may sit in the file.
for word in ('C:', 'navya', 'NAVID', 'users', 'cpu', 'gpu', 'RTX'):
    assert word.lower() not in raw.lower(), 'docs/needs.json names %r' % word
# The section renders: a made-up measured file gives the five lines and the markers; an unmeasured one gives nothing.
made = json.loads(raw)
made.update(measured=True, setup_download_mb=480, setup_peak_free_disk_mb=9000, game_peak_memory_mb_30min=3000)
made['installed_mb'] = {'firered': 900, 'firered_letsgo': 4200, 'firered_letsgo_diamond': 5300}
made['lowest_graphics_frame_ms'] = {'value': 8.25, 'options': ['SHADOWS OFF']}
lines = nr.section(made)
assert lines[0] == nr.BEGIN and lines[-2] == nr.END and lines[1] == '## What you need' and len([l for l in lines if l.startswith('- ')]) == 5, lines
assert '4.1 GB' in ' '.join(lines) and '480 MB' in ' '.join(lines), lines
assert nr.section(dict(made, measured=False)) == []
# Writing the section into a README puts it before Install, and writing an unmeasured file takes it out again.
base = '# T\n\n## What\n\nx\n\n## Install\n\n1. y\n'
put = nr.rewrite(base, made)
assert put.index('## What you need') < put.index('## Install') and nr.between(put), put
assert nr.rewrite(put, dict(made, measured=False)) == base, nr.rewrite(put, dict(made, measured=False))
# A measured file with a number missing is refused.
try:
    nr.section(dict(made, setup_download_mb=None))
    raise SystemExit('a missing number was accepted')
except AssertionError:
    pass
print('needs readme: ok')
