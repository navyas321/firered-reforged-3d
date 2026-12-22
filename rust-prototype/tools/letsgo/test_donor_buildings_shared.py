"""setup-speed: a donor building's parts read by one map's process are handed to the next through the run's folder (share_things): the second reads no model, and
gets the same parts. Made parts, no game file."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
from test_gate_slide import solid  # noqa: E402
from test_meet_ground import box_building  # noqa: E402

PARTS = [box_building(0.0, 8.0, 1.0, 4.5), solid((2, 0), 5.0, 8.0, 3.0, 5.6, 2.0, y0=0.2)]
DOOR = dict(opening='down', bbox=(3.0, 5.0, 3.875, 4.0), centre=(4.0, 3.9375), node='door', parts=[(1, 0)], kind='gate')


def build(**more):
    """building_parts as one process of a run asks it: its own record and caches; returns (parts, models read)."""
    reads = []

    class Models:
        def aparts(self, rec, trees=True):
            reads.append(rec['name'])
            return PARTS

        def boxes(self, rec):
            return PARTS

        def lighten(self, rec):
            pass
    imp._BUILDINGS.clear()
    rec = dict(area='road', name='road_gate', root=(1.0, 2.0, 0.5), doors=[DOOR], **more)
    return imp.building_parts(Models(), rec, DOOR), reads


def test_the_second_process_of_a_run_reads_no_donor_model(tmp_path, monkeypatch):
    monkeypatch.setenv(imp.AREA_THINGS_ENV, str(tmp_path))
    first, read_first = build()
    second, read_second = build()
    assert read_first == ['road_gate'] and read_second == [], (read_first, read_second)
    assert second == first and first, 'the same parts, in the same order'


def test_without_the_runs_folder_or_for_a_joined_building_the_model_is_read(tmp_path, monkeypatch):
    monkeypatch.delenv(imp.AREA_THINGS_ENV, raising=False)
    assert build()[1] == ['road_gate'] and build()[1] == ['road_gate']
    monkeypatch.setenv(imp.AREA_THINGS_ENV, str(tmp_path))
    build()
    assert build(joined={'some/node'})[1] == ['road_gate'], 'a split building joined in: its parts are this map own'
