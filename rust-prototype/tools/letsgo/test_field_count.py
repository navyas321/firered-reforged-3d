"""setup-map-count: Setup counts the lines "field: <map> (n of N)" a run prints; every map the run makes prints exactly one, the last reads N of N."""
import io
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import field_parts  # noqa: E402
import import_letsgo_field as ilf  # noqa: E402


class FieldCountTest(unittest.TestCase):
    ORDER, CAVES, ISLES, HARBOURS = ['pewter', 'route3'], ['dotted_hole_1f', 'navel_rock_1f'], ['one_island'], ['ssanne_exterior']

    def run_all(self, want=None):
        made = ilf.field_made(self.ORDER, want, self.CAVES, self.ISLES, self.HARBOURS)
        lines = []
        c = ilf.FieldCount(len(made), say=lines.append)
        got = list(c.each(m for m in self.ORDER if not want or m in want))
        got += list(c.each(m for m in self.CAVES if not want or m in want))
        got += list(c.each(m for m in self.ISLES if not want or m in want))
        got += list(c.each(m for m in self.HARBOURS if not want or m in want))
        return made, got, lines

    def test_one_map_of_each_way_of_being_made_counts_to_n_of_n(self):
        made, got, lines = self.run_all()
        self.assertEqual(got, made)
        self.assertEqual(len(lines), 6)
        self.assertEqual(lines[-1], 'field: ssanne_exterior (6 of 6)')
        for i, line in enumerate(lines, 1):
            m = field_parts.FIELD_LINE.match(line)
            self.assertTrue(m, line)
            self.assertEqual((int(m.group(2)), int(m.group(3))), (i, 6))

    def test_no_map_is_counted_twice(self):
        lines = []
        c = ilf.FieldCount(3, say=lines.append)
        self.assertEqual(list(c.each(['a', 'b', 'a'])) + list(c.each(['b', 'c'])), ['a', 'b', 'c'])
        self.assertEqual(lines, ['field: a (1 of 3)', 'field: b (2 of 3)', 'field: c (3 of 3)'])

    def test_an_update_that_names_maps_counts_only_those_to_n_of_n(self):
        made, got, lines = self.run_all(want=['route3', 'navel_rock_1f', 'ssanne_exterior'])
        self.assertEqual(made, ['route3', 'navel_rock_1f', 'ssanne_exterior'])
        self.assertEqual(lines[-1], 'field: ssanne_exterior (3 of 3)')
        self.assertEqual(len(lines), 3)

    def test_a_part_numbers_from_its_base(self):
        lines = []
        c = ilf.FieldCount(10, done=7, say=lines.append)
        list(c.each(['x', 'y']))
        self.assertEqual(lines, ['field: x (8 of 10)', 'field: y (9 of 10)'])

    def test_every_loop_of_the_importer_counts_through_the_counter(self):
        src = open(ilf.__file__, encoding='utf-8').read()
        body = src[src.index('counter = FieldCount('):src.index("if __name__ == '__main__':")]
        self.assertEqual(len(re.findall(r'counter\.each\(', body)), 4, 'the table, the Sevii caves, the islands and the harbours')
        self.assertNotIn("print(f'field: {mid} (", body, 'no loop prints its own count line')

    def test_the_real_whole_run_counts_156_maps_once_each(self):
        only, order = ilf.field_order(None)
        maps = ilf.world()
        made = ilf.field_made(only and [m for m in ilf.plan() if m in only], None, ilf.sevii_maps(maps) + ilf.rowless_caves(maps), ilf.sevii_islands(maps), list(ilf.HARBOURS))
        self.assertEqual(len(made), len(order))
        self.assertEqual(sorted(made), sorted(order))


if __name__ == '__main__':
    unittest.main()
