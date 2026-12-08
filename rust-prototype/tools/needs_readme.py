"""docs/needs.json (what the setup proof measured) -> the README's "What you need" section.

Numbers only, measured on fresh installs (setup-clean-install-proof), never typed into the README by hand. While `measured` is false there
is no section: the README says nothing it has not measured. Run:
  python -I tools/needs_readme.py          check: the README holds exactly what the file says
  python -I tools/needs_readme.py write    rewrite the section (and put it before "## Install")
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
NEEDS = ROOT / 'docs' / 'needs.json'
README = ROOT / 'README.md'
BEGIN = '<!-- needs:begin (made from docs/needs.json by tools/needs_readme.py) -->'
END = '<!-- needs:end -->'
CHOICES = [('firered', 'FireRed only'), ('firered_letsgo', "FireRed and Let's Go"), ('firered_letsgo_diamond', "FireRed, Let's Go and Brilliant Diamond")]
KEYS = {'measured', 'setup_download_mb', 'installed_mb', 'setup_peak_free_disk_mb', 'game_peak_memory_mb_30min', 'lowest_graphics_frame_ms', 'report'}


def load():
    needs = json.loads(NEEDS.read_text(encoding='utf-8'))
    assert set(needs) == KEYS, 'docs/needs.json keys: %r' % sorted(needs)
    assert set(needs['installed_mb']) == {k for k, _ in CHOICES}, 'one installed size for each file choice'
    assert set(needs['lowest_graphics_frame_ms']) == {'value', 'options'}
    return needs


def numbers(needs):
    """Every number the file holds, in one list."""
    return [needs['setup_download_mb'], needs['setup_peak_free_disk_mb'], needs['game_peak_memory_mb_30min'], needs['lowest_graphics_frame_ms']['value'], *needs['installed_mb'].values()]


def gb(mb):
    return '%.1f GB' % (mb / 1024) if mb >= 1024 else '%d MB' % round(mb)


def section(needs):
    """The README's lines for this file, or [] while nothing is measured."""
    if not needs['measured']:
        return []
    values = numbers(needs)
    assert all(isinstance(v, (int, float)) and not isinstance(v, bool) and v > 0 for v in values), 'measured is true but a number is missing'
    frame = needs['lowest_graphics_frame_ms']
    assert frame['options'] and all(isinstance(o, str) for o in frame['options']), 'the frame time names the option list it was measured with'
    lines = [BEGIN, '## What you need', '',
             '- **Download:** the Setup file is %s.' % gb(needs['setup_download_mb']),
             '- **Disk space once installed:** ' + '; '.join('%s: %s' % (name, gb(needs['installed_mb'][k])) for k, name in CHOICES) + '.',
             '- **Free disk while Setup runs:** %s at its peak.' % gb(needs['setup_peak_free_disk_mb']),
             '- **Memory:** the game used up to %s in a 30 minute run.' % gb(needs['game_peak_memory_mb_30min']),
             '- **Speed:** on the lowest graphics setting (%s) a frame took %.1f ms on the test PC.' % (', '.join(frame['options']), frame['value']),
             END, '']
    return lines


def between(text):
    """The text of the README's marked block, or None."""
    if BEGIN not in text:
        return None
    a = text.index(BEGIN)
    b = text.index(END, a) + len(END)
    return text[a:b]


def rewrite(text, needs):
    want = section(needs)
    old = between(text)
    if old is not None:
        end = text.index(old) + len(old)
        text = text[:text.index(old)] + text[end:].lstrip('\r\n')
    if want:
        at = text.index('## Install')
        text = text[:at] + '\n'.join(want) + '\n' + text[at:]
    return text


def check():
    needs = load()
    text = README.read_text(encoding='utf-8').replace('\r\n', '\n')
    held = between(text)
    want = '\n'.join(section(needs)).rstrip('\n')
    assert (held or '') == want, 'the README differs from docs/needs.json (run: python -I tools/needs_readme.py write)\nREADME: %r\nfile:   %r' % (held, want)
    return needs


if __name__ == '__main__':
    if sys.argv[1:] == ['write']:
        crlf = b'\r\n' in README.read_bytes()
        out = rewrite(README.read_text(encoding='utf-8').replace('\r\n', '\n'), load())
        README.write_bytes((out.replace('\n', '\r\n') if crlf else out).encode('utf-8'))
    else:
        needs = check()
        print('needs: %s' % ('measured' if needs['measured'] else 'not measured yet, no README section'))
