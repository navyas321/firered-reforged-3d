import json, os, tempfile, unittest
import tour_read_import as t

REPLY = """pallet | n | floating: tree above the fence | right of Oak's lab
ssanne_1f_room3 | top | missing-door: no door at the way out | south wall, near cell 2,1
ssanne_1f_room3 | top | missing-door: no door at the way out | south wall, near cell 2,1
route1 | all | flat-sky | whole view
route1 | up | hole | left
this is chatter without bars
READ batch-02: 11 of 12
"""


class TourReadImport(unittest.TestCase):
    def test_sample_reply(self):
        entries, problems, read = t.parse(REPLY)
        self.assertEqual(len(entries), 4)
        self.assertEqual(read, (11, 12))
        self.assertEqual(len(problems), 1)  # the bad view, never guessed
        with tempfile.TemporaryDirectory() as q:
            os.makedirs(os.path.join(q, 'open'))
            old = 'look|tour|route1|flat-sky|whole-view'
            with open(os.path.join(q, 'open', 'BUG-00000001.json'), 'w') as f:
                json.dump({'signature': old}, f)
            recs, skipped = t.records(entries, t.filed_signatures(q))
        self.assertEqual([r['map'] for r in recs], ['pallet', 'ssanne_1f_room3'])
        self.assertEqual(recs[1]['signature'], 'look|tour|ssanne_1f_room3|missing-door|south-wall,-near-cell-2,1')
        self.assertEqual(len(skipped), 2)  # the repeat in the reply, and the one already filed
        self.assertTrue(all(r['kind'] == 'look' and r['leg'] == 'tour' for r in recs))


if __name__ == '__main__':
    unittest.main()
