"""Run: python -I tools/test_known_faults_sync.py. Fails when a rule names an entry docs/known-faults.json lacks, a stop named in the
rules is not an entry, or a made queue record or board row with no rule is not listed. ASCII only."""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import known_faults as kf
import known_faults_sync as ks

rules = ks.load_rules()
ids = [f['id'] for f in kf.load()]
assert ks.check_rules(rules, ids) == [], 'rules name missing entries: %r' % ks.check_rules(rules, ids)
assert ks.check_rules({'queue_signature': [{'entry': 'no-such-entry'}], 'rows': [], 'queue_kind': {}, 'stops': {}}, ids) == ['no-such-entry']

recs = [
    {'id': 'BUG-a', 'kind': 'spike', 'signature': 'spike|route1'},
    {'id': 'BUG-b', 'kind': 'look', 'signature': 'look|K01|sheet-to-read'},
    {'id': 'BUG-c', 'kind': 'new-kind-nobody-mapped', 'signature': 'new-kind-nobody-mapped|x'},
]
rows = [
    {'id': 'stills99-anything', 'state': 'open'},
    {'id': 'a-row-no-rule-covers', 'state': 'claimed'},
    {'id': 'a-merged-row-needs-no-rule', 'state': 'merged'},
]
lost_records, lost_rows = ks.unlisted(rules, recs, rows)
assert lost_records == ['BUG-c'], lost_records
assert lost_rows == ['a-row-no-rule-covers'], lost_rows
assert ks.match_record(rules, 'spike', 'spike|route1')['entry'] == 'frame-stutter'
assert 'not_a_fault' in ks.match_record(rules, 'look', 'look|K01|sheet-to-read')
assert ks.match_row(rules, 'stable-bar-known-faults-sync')['not_a_fault']
assert ks.match_record(rules, 'check-failed', 'check|C15|game-died')['entry'] == 'game-stops-in-test-runs'
assert 'not_a_fault' in ks.match_record(rules, 'check-failed', 'check|C12|the scenery of celadon is loaded')
assert ks.match_record(rules, 'look', 'look|indigo_plateau_center|ground-floor-unbuilt')['entry'] == 'league-rooms-lose-look'
assert ks.match_row(rules, 'gpu-device-lost-under-load')['entry'] == 'graphics-device-lost'
assert 'not_a_fault' in ks.match_row(rules, 'setup-battle-art-stall-under-load')   # its entry is gone: the stall was not seen again
import json
import tempfile
with tempfile.TemporaryDirectory() as d:
    q = pathlib.Path(d) / 'open'
    q.mkdir()
    (q / 'BUG-a.json').write_text(json.dumps(recs[0]), encoding='utf-8')
    board = pathlib.Path(d) / 'BOARD.json'
    board.write_text(json.dumps({'rows': [rows[0], rows[2]]}), encoding='utf-8')
    assert ks.main(['--queue', str(q), '--board', str(board)]) == 0, 'mapped data must exit 0'
    (q / 'BUG-c.json').write_text(json.dumps(recs[2]), encoding='utf-8')
    assert ks.main(['--queue', str(q), '--board', str(board)]) == 1, 'an unmapped record must exit 1'
print('known faults sync: %d rules checked' % (len(rules['queue_signature']) + len(rules['rows']) + len(rules['queue_kind'])))
