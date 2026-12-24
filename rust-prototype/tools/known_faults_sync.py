"""Lists what the play-test queue and the board have that docs/known-faults.json does not cover.
Run: python -I tools/known_faults_sync.py --queue <playtest/queue/open> --board <line/BOARD.json>
Every queue record (by its signature, then its kind) and every board row in state open, claimed or pr (by its id) is matched by
tools/known_faults_rules.json to an entry of docs/known-faults.json, or marked not a fault a player can meet (tooling, process).
Anything with no rule is listed and the exit code is 1; a rule naming an entry the file does not have is an error. ASCII only.
"""
import argparse
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import known_faults as kf

RULES = pathlib.Path(__file__).resolve().parent / 'known_faults_rules.json'
ROW_STATES = ('open', 'claimed', 'pr')


def load_rules():
    return json.loads(RULES.read_text(encoding='utf-8'))


def rule_targets(rules):
    """Every entry id a rule names."""
    out = set()
    for r in rules['queue_signature'] + rules['rows'] + list(rules['queue_kind'].values()):
        if 'entry' in r:
            out.add(r['entry'])
    out.update(rules['stops'])
    out.update(rules.get('approved', {}))      # D-1153: the entries the owner approved as known
    return out


def check_rules(rules, ids):
    return sorted(rule_targets(rules) - set(ids))


def match_record(rules, kind, signature):
    """-> the rule (a dict with entry or not_a_fault) for a queue record, or None."""
    for r in rules['queue_signature']:
        if re.search(r['match'], signature):
            return r
    return rules['queue_kind'].get(kind)


def match_row(rules, row_id):
    for r in rules['rows']:
        if re.search(r['match'], row_id):
            return r
    return None


def read_json(path):
    return json.loads(pathlib.Path(path).read_text(encoding='utf-8-sig'))


def unlisted(rules, records, rows):
    """-> (record ids with no rule, row ids with no rule)."""
    lost_records = [r['id'] for r in records if match_record(rules, r['kind'], r['signature']) is None]
    lost_rows = [r['id'] for r in rows if r['state'] in ROW_STATES and match_row(rules, r['id']) is None]
    return lost_records, lost_rows


def named_by_records(records):
    """Every entry id the `known` field of an open record names (a record filed for a published known problem carries it)."""
    out = set()
    for r in records:
        known = r.get('known') or []
        out.update([known] if isinstance(known, str) else known)
    return out


def entries_without_open_record(ids, records, pointed=(), rules=None):
    """The entries of docs/known-faults.json no open record names (`known`), no rule maps a record or a board row to (`pointed`), and the owner did not approve as known
    (D-1153, rules['approved']) or list as a stop (rules['stops']). An entry like that is a known problem nobody is fixing: the list and the records are tied."""
    exempt = set(rules.get('approved', {})) | set(rules.get('stops', {})) if rules else set()
    have = named_by_records(records) | set(pointed)
    return [i for i in ids if i not in have and i not in exempt]


def entries_closed_with(record, still_open):
    """The entries a closing record takes off the list: those its `known` field names that no other open record (`still_open`) names."""
    named = named_by_records([record])
    return sorted(named - named_by_records([r for r in still_open if r.get('id') != record.get('id')]))


def drop_entries(path, drop):
    """Takes the entries `drop` out of the known-faults file at `path` (the rest of its text and its line ends kept as they were, whether an entry is one line or
    many); returns the ids dropped."""
    p = pathlib.Path(path)
    text = p.read_bytes().decode('utf-8')
    spans = []
    gone = []
    for m in re.finditer(r'\{\s*"id":\s*"([^"]+)"', text):
        if m.group(1) not in drop:
            continue
        end = json.JSONDecoder().raw_decode(text, m.start())[1]
        start = text.rfind('\n', 0, m.start()) + 1
        spans.append((start, re.compile(r',?[ \t]*\r?\n?').match(text, end).end()))
        gone.append(m.group(1))
    for start, end in reversed(spans):
        text = text[:start] + text[end:]
    # the last entry has no comma after it: a dropped last entry leaves a comma after the one before it
    text = re.sub(r',(\s*\n\s*\])', r'\1', text)
    json.loads(text)
    p.write_bytes(text.encode('utf-8'))
    return gone


def drop_rules(path, drop):
    """Takes the rules of known_faults_rules.json that name an entry in `drop` out of the file at `path` (one rule a line): check_rules refuses a rule whose entry
    is gone, so closing a record left the list's own test red until somebody took the rule out by hand."""
    p = pathlib.Path(path)
    raw = p.read_bytes().decode('utf-8')
    end = '\r\n' if '\r\n' in raw else '\n'      # its line ends stay as they are
    lines = raw.replace('\r\n', '\n').split('\n')
    gone = [m.group(1) for line in lines for m in [re.match(r'\s*\{"match": .*"entry": "([^"]+)"\}', line)] if m and m.group(1) in drop]
    keep = [line for line in lines if not any(re.match(r'\s*\{"match": .*"entry": "%s"\}' % re.escape(e), line) for e in gone)]
    text = re.sub(r',(\s*\n\s*\])', r'\1', '\n'.join(keep))
    json.loads(text)
    p.write_bytes(text.replace('\n', end).encode('utf-8'))
    return gone


def close_record(record_path, queue, faults_path=None, write_readme=True, rules_path=None):
    """What closing a record does to the known-faults list: the entries its `known` field names come off the list (docs/known-faults.json and the README's
    list made from it), unless another open record in `queue` still names them. Called by tools/playtest.ps1 -Close (and the close of older records) after the record
    has moved to closed. Returns the ids dropped."""
    record = read_json(record_path)
    others = [read_json(p) for p in sorted(pathlib.Path(queue).glob('*.json'))]
    drop = entries_closed_with(record, others)
    if not drop:
        return []
    gone = drop_entries(faults_path or kf.FILE, drop)
    if rules_path or not faults_path:
        drop_rules(rules_path or RULES, gone)
    if gone and write_readme:
        kf.main(['write-readme'])
    return gone


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('--queue', required=True, help='the play-test queue folder of open records')
    ap.add_argument('--board', help='line/BOARD.json')
    ap.add_argument('--closed', help='a record just closed (its file in queue/closed): its known-faults entries come off the list')
    args = ap.parse_args(argv)
    if args.closed:
        gone = close_record(args.closed, args.queue)
        print('known-faults entries taken off the list: %s' % (gone or 'none'))
        return 0
    if not args.board:
        ap.error('--board is needed unless --closed is given')
    rules = load_rules()
    faults = kf.load()
    ids = [f['id'] for f in faults]
    bad = check_rules(rules, ids)
    if bad:
        print('rules name entries docs/known-faults.json does not have: %s' % bad)
        return 1
    records = [read_json(p) for p in sorted(pathlib.Path(args.queue).glob('*.json'))]
    rows = read_json(args.board)['rows']
    lost_records, lost_rows = unlisted(rules, records, rows)
    used = {m['entry'] for m in (match_record(rules, r['kind'], r['signature']) for r in records) if m and 'entry' in m}
    used |= {m['entry'] for m in (match_row(rules, r['id']) for r in rows if r['state'] in ROW_STATES) if m and 'entry' in m}
    print('queue records: %d, open board rows: %d' % (len(records), sum(1 for r in rows if r['state'] in ROW_STATES)))
    print('queue records with no rule: %s' % (lost_records or 'none'))
    print('board rows with no rule: %s' % (lost_rows or 'none'))
    lonely = entries_without_open_record(ids, records, used, rules)
    print('entries with no open record (an entry nobody is fixing; fails): %s' % (lonely or 'none'))
    print('stops and crashes: %s' % ', '.join('%s (%s)' % (k, v) for k, v in rules['stops'].items()))
    print('lost saves: %s' % rules['lost_save'])
    return 1 if (lost_records or lost_rows or lonely) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
