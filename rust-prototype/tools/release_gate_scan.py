"""The release gate's fail rule (row release-gate-launches-the-built-game, D-925). Read by tools/release-gate.ps1; stdlib only.

A release is not published when the game built for it, run on the proof copy, wrote an error into its log or left a still
unmade. This file is the whole rule, with no list of errors that are allowed:

  a line of a run's *-errors.log fails the gate when it has the log level ERROR, says a thread panicked, is a compiler's
  "error:" line, or names a shader fault (a redefinition, a .wgsl line and column, naga, a shader that failed, was invalid
  or could not be created). INFO and WARN lines (the screenshot writer warns every run) are not errors.
  A still the tour or the battle was to make and did not is a fault too: it is named, the log is not asked.

usage: python -I tools/release_gate_scan.py --log <file> [--log <file> ...] [--still <file> ...]
Prints one line, "GATE FAILED: ..." and exits 41 for the first fault found (logs in the order given, then stills), else
"GATE PASSED: <n> logs, <m> stills" and exits 0. Exit 2 is a usage fault.
"""
import re
import sys
from pathlib import Path

ANSI = re.compile(r'\x1b\[[0-9;]*m')
FAULT = re.compile(
    r"\bERROR\b"
    r"|\bpanicked at\b|thread '[^']*' panicked"
    r"|^\s*error(\[\w+\])?:"
    r"|redefinition of"
    r"|\.wgsl:\d+:\d+|\.wgsl:\d+"
    r"|(?i:\bnaga\b)"
    r"|(?i:shader[^\n]*\b(failed|invalid|error|could not|cannot))",
    re.M)
STRICT_CASE = re.compile(r"\bERROR\b|\bpanicked at\b|redefinition of")


def fault_lines(text):
    """The lines of one log that fail the gate, color codes cut off, in order."""
    out = []
    for raw in text.splitlines():
        line = ANSI.sub('', raw)
        if not line.strip():
            continue
        # ERROR is the log level and is upper case: a lower-case "error" inside an INFO line is not it.
        if FAULT.search(line) and (STRICT_CASE.search(line) or not re.search(r'\b(INFO|WARN|DEBUG|TRACE)\b', line)):
            out.append(line.strip())
    return out


def first_fault(logs, stills=()):
    """(kind, where, line) of the first fault, or None. A log that is not there is a fault: the game did not run."""
    for p in logs:
        path = Path(p)
        if not path.is_file():
            return ('log', str(p), 'the game wrote no errors log: it did not run')
        bad = fault_lines(path.read_text(encoding='utf-8', errors='replace'))
        if bad:
            return ('log', path.name, bad[0])
    for p in stills:
        path = Path(p)
        if not path.is_file() or path.stat().st_size == 0:
            return ('still', str(p), 'the still was not made')
    return None


def main(argv):
    logs, stills, i = [], [], 0
    while i < len(argv):
        if argv[i] in ('--log', '--still') and i + 1 < len(argv):
            (logs if argv[i] == '--log' else stills).append(argv[i + 1])
            i += 2
        else:
            print(__doc__)
            return 2
    if not logs:
        print(__doc__)
        return 2
    f = first_fault(logs, stills)
    if f:
        kind, where, line = f
        print('GATE FAILED: %s %s: %s' % (kind, where, line[:300]))
        return 41
    print('GATE PASSED: %d logs, %d stills' % (len(logs), len(stills)))
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
