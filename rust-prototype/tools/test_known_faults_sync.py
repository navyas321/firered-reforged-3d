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
# The pause between two maps is mended (#1679): a spike record is no longer a named entry, the rules file says why.
assert 'not_a_fault' in ks.match_record(rules, 'spike', 'spike|route1')
assert 'not_a_fault' in ks.match_record(rules, 'look', 'look|K01|sheet-to-read')
assert ks.match_row(rules, 'stable-bar-known-faults-sync')['not_a_fault']
assert 'not_a_fault' in ks.match_record(rules, 'check-failed', 'check|C15|game-died')
assert 'not_a_fault' in ks.match_record(rules, 'check-failed', 'check|C12|the scenery of celadon is loaded')
assert 'not_a_fault' in ks.match_record(rules, 'look', 'look|indigo_plateau_center|ground-floor-unbuilt')
assert 'not_a_fault' in ks.match_row(rules, 'gpu-device-lost-under-load')
assert 'not_a_fault' in ks.match_row(rules, 'setup-battle-art-stall-under-load')   # its entry is gone: the stall was not seen again
import json
import tempfile
with tempfile.TemporaryDirectory() as d:
    q = pathlib.Path(d) / 'open'
    q.mkdir()
    (q / 'BUG-a.json').write_text(json.dumps(recs[0]), encoding='utf-8')
    board = pathlib.Path(d) / 'BOARD.json'
    board.write_text(json.dumps({'rows': [rows[0], rows[2]]}), encoding='utf-8')
    # changed on purpose (known problems tied to open records): main now also fails an entry no open record names, so the made record names every entry
    # (`known`) here; the real queue has the records the entries were filed as
    (q / 'BUG-a.json').write_text(json.dumps(dict(recs[0], known=ids)), encoding='utf-8')
    assert ks.main(['--queue', str(q), '--board', str(board)]) == 0, 'mapped data must exit 0'
    (q / 'BUG-c.json').write_text(json.dumps(recs[2]), encoding='utf-8')
    assert ks.main(['--queue', str(q), '--board', str(board)]) == 1, 'an unmapped record must exit 1'

    # known problems tied to open records: an entry no open record names fails; closing a record takes its entries off the list
    entries = ['story-a', 'story-b', 'frame-stutter']
    open_recs = [{'id': 'BUG-1', 'known': ['story-a']}, {'id': 'BUG-2', 'known': ['story-b']}]
    assert ks.entries_without_open_record(entries, open_recs, pointed={'frame-stutter'}) == []
    assert ks.entries_without_open_record(entries, open_recs[:1], pointed={'frame-stutter'}) == ['story-b'], 'an entry with no open record is listed'
    assert ks.entries_without_open_record(entries, open_recs[:1], pointed={'frame-stutter'}, rules={'approved': {'story-b': 'x'}, 'stops': {}}) == [], 'an approved entry needs none'
    assert ks.entries_closed_with(open_recs[0], open_recs) == ['story-a']
    assert ks.entries_closed_with(open_recs[0], open_recs + [{'id': 'BUG-3', 'known': ['story-a']}]) == [], 'another open record still names it: it stays'
    faults = pathlib.Path(d) / 'known-faults.json'
    faults.write_text('{\n  "faults": [\n    {"id": "story-a", "x": 1},\n    {"id": "story-b", "x": 2},\n    {"id": "frame-stutter", "x": 3}\n  ]\n}\n', encoding='utf-8')
    assert ks.drop_entries(faults, ['story-a', 'frame-stutter']) == ['story-a', 'frame-stutter']
    assert [e['id'] for e in json.loads(faults.read_text(encoding='utf-8'))['faults']] == ['story-b'], 'the file still reads after its last entry went'
    # the list as it is written now: one entry over many lines, a list inside it, CRLF
    faults.write_bytes(b'{\r\n  "faults": [\r\n    {\r\n      "id": "story-a",\r\n      "versions": [\r\n        "1.3.3"\r\n      ]\r\n    },\r\n    {\r\n      "id": "story-b"\r\n    },\r\n    {\r\n      "id": "frame-stutter"\r\n    }\r\n  ]\r\n}\r\n')
    assert ks.drop_entries(faults, ['story-a', 'frame-stutter']) == ['story-a', 'frame-stutter'], 'an entry over many lines is taken out too'
    assert faults.read_bytes() == b'{\r\n  "faults": [\r\n    {\r\n      "id": "story-b"\r\n    }\r\n  ]\r\n}\r\n', 'the rest stays byte for byte'
    closed = pathlib.Path(d) / 'closed.json'
    closed.write_text(json.dumps({'id': 'BUG-2', 'known': ['story-b']}), encoding='utf-8')
    (q / 'BUG-1.json').write_text(json.dumps(open_recs[0]), encoding='utf-8')
    rfile = pathlib.Path(d) / 'rules.json'
    rfile.write_text('{"queue_signature": [\n    {"match": "^look\\\\|keeps$", "entry": "keeps"},\n    {"match": "^look\\\\|story-b$", "entry": "story-b"}\n  ]}\n', encoding='utf-8')
    assert ks.close_record(closed, q, faults, write_readme=False, rules_path=rfile) == ['story-b']
    assert [r['entry'] for r in json.loads(rfile.read_text(encoding='utf-8'))['queue_signature']] == ['keeps'], 'the rule of the fallen entry goes with it'
    rfile.write_bytes(b'{"queue_signature": [\r\n    {"match": "^a$", "entry": "a"},\r\n    {"match": "^b$", "entry": "b"}\r\n  ]}\r\n')
    assert ks.drop_rules(rfile, ['b']) == ['b'] and rfile.read_bytes().count(b'\n') == rfile.read_bytes().count(b'\r\n') == 3, 'the file keeps its line ends'
    assert json.loads(faults.read_text(encoding='utf-8'))['faults'] == [], 'closing the record took its entry off the list'
print('known faults sync: %d rules checked' % (len(rules['queue_signature']) + len(rules['rows']) + len(rules['queue_kind'])))
