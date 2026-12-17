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


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('--queue', required=True, help='the play-test queue folder of open records')
    ap.add_argument('--board', required=True, help='line/BOARD.json')
    args = ap.parse_args(argv)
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
    print('entries no record or row points at: %s' % ([i for i in ids if i not in used] or 'none'))
    print('stops and crashes: %s' % ', '.join('%s (%s)' % (k, v) for k, v in rules['stops'].items()))
    print('lost saves: %s' % rules['lost_save'])
    return 1 if (lost_records or lost_rows) else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
