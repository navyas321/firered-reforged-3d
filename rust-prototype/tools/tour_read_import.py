#!/usr/bin/env python3
"""Turns a reader's reply on one map-tour batch (see rust-prototype/playtest-fable-read-prompt.md (copy at FB/playtest/fable-read-prompt.md)) into look records.

  tour_read_import.py REPLY.txt [--queue DIR] [--sheets DIR] [--out faults.json]

Each line `map | view | fault | where` becomes {kind 'look', signature 'look|tour|<map>|<fault class>|<where>', leg 'tour',
map, text, picture} in the JSON list that `playtest.ps1 -AddRead -File <json>` files into the 0.18.0 bug list. A line is
dropped when its signature is already filed (any folder of the queue: open, taken, fixed, closed) or repeats an earlier
line of the reply; lines that do not parse are reported, never guessed. The trailing `READ batch-NN: a of b` line is
checked: fewer sheets read than in the batch is reported.
"""
import argparse, glob, json, os, re, sys

CLASSES = ('missing-door', 'floating', 'two-waters', 'invisible-wall', 'hole', 'wrong-scale', 'flat-sky', 'other')
VIEWS = ('n', 'e', 's', 'w', 'top', 'all')


def slug(text):
    return re.sub(r'[^a-z0-9,]+', '-', text.lower()).strip('-')[:40]


def parse(text):
    """-> (entries, problems, read) with read = (read, total) or None."""
    entries, problems, read = [], [], None
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip().lstrip('-*').strip()
        if not line:
            continue
        m = re.match(r'READ\s+\S+:\s*(\d+)\s+of\s+(\d+)', line, re.I)
        if m:
            read = (int(m.group(1)), int(m.group(2)))
            continue
        parts = [p.strip() for p in line.split('|')]
        if len(parts) != 4 or not re.fullmatch(r'[a-z0-9_]+', parts[0]):
            if '|' in line:
                problems.append(f'line {n}: not "map | view | fault | where": {line[:80]}')
            continue
        mp, view, fault, where = parts
        view = view.lower()
        cls = next((c for c in CLASSES if fault.lower().startswith(c)), 'other')
        if view not in VIEWS:
            problems.append(f'line {n}: view "{view}" is not one of {"/".join(VIEWS)}: {line[:80]}')
            continue
        entries.append({'map': mp, 'view': view, 'class': cls, 'fault': fault, 'where': where})
    return entries, problems, read


def filed_signatures(queue):
    sigs = set()
    for p in glob.glob(os.path.join(queue, '*', '*.json')):
        try:
            with open(p, encoding='utf-8-sig') as f:
                s = json.load(f).get('signature')
        except Exception:
            continue
        if s:
            sigs.add(s)
    return sigs


def records(entries, filed, sheets=None):
    out, seen, skipped = [], set(), []
    for e in entries:
        sig = f"look|tour|{e['map']}|{e['class']}|{slug(e['where'])}"
        if sig in filed or sig in seen:
            skipped.append(sig)
            continue
        seen.add(sig)
        pic = ''
        if sheets:
            hit = glob.glob(os.path.join(sheets, '**', e['map'] + '.jpg'), recursive=True)
            pic = hit[0] if hit else ''
        out.append({'kind': 'look', 'signature': sig, 'leg': 'tour', 'beat': e['view'], 'map': e['map'],
                    'text': f"{e['fault']} ({e['view']}; {e['where']})", 'picture': pic})
    return out, skipped


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('reply')
    ap.add_argument('--queue', default=os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'playtest', 'queue'))
    ap.add_argument('--sheets')
    ap.add_argument('--out', default='tour-read-faults.json')
    a = ap.parse_args()
    with open(a.reply, encoding='utf-8') as f:
        entries, problems, read = parse(f.read())
    recs, skipped = records(entries, filed_signatures(a.queue) if os.path.isdir(a.queue) else set(), a.sheets)
    with open(a.out, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(recs, f, indent=2)
    for p in problems:
        print('PROBLEM', p)
    if read and read[0] < read[1]:
        print(f'PROBLEM only {read[0]} of {read[1]} sheets were read')
    if read is None:
        print('PROBLEM no "READ batch-NN: a of b" line: cannot tell whether every sheet was read')
    print(f'{len(recs)} new, {len(skipped)} already filed or repeated -> {a.out}; file with playtest.ps1 -AddRead -File {a.out}')
    return 1 if problems or read is None or read[0] < read[1] else 0


if __name__ == '__main__':
    sys.exit(main())
