"""water-pass-speed: the door table's models are read by worker processes (door_table_in_workers), the table the same as door_table's, in the same order."""
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as F  # noqa: E402


class StubModels:
    """Stands for Models: the doors of a model are made from its key alone; `work` is remembered."""

    def __init__(self, romfs, work):
        self.work = work
        os.makedirs(work, exist_ok=True)
        open(os.path.join(work, 'mark.txt'), 'w').write('x')

    def doors_of(self, area, name, root):
        return dict(doors=[(area, name, root[0])], boxes=None if name.endswith('a') else [(root[1], 1)])


class DoorTable(unittest.TestCase):
    def setUp(self):
        self.real = (F.Models, F.table_model_keys)
        F.Models = StubModels
        F.table_model_keys = lambda: [('area01', 'town001_00', (1.0, 2.0, 3.0)), ('area01', 'road00a', (0.0, 5.0, 3.0)), ('area02', 'town002_00', (9.0, 9.0, 3.0))]

    def tearDown(self):
        F.Models, F.table_model_keys = self.real

    def test_the_table_of_the_workers_is_the_serial_one_in_the_same_order(self):
        serial = {k: StubModels('r', tempfile.mkdtemp()).doors_of(*k) for k in F.table_model_keys()}
        work = tempfile.mkdtemp()
        got = F.door_table_in_workers('romfs', work, n=1)
        self.assertEqual(got, serial)
        self.assertEqual(list(got), list(serial))
        self.assertEqual(F.door_table(StubModels('r', tempfile.mkdtemp())), serial, 'door_table itself is as it was')

    def test_a_workers_work_folder_is_its_own_and_is_taken_away(self):
        work = tempfile.mkdtemp()
        F.door_table_in_workers('romfs', work, n=1)
        self.assertEqual([f for f in os.listdir(work) if f.startswith('doors-')], [])


if __name__ == '__main__':
    unittest.main()
