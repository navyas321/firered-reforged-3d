"""The door models' pictures are exported ONCE per run, by the whole run's parent, and its part processes read that folder (row
door-pictures-once: the 12-21 import ran the step 157 times, once for the run and again in each of the 156 map processes, 442 s in all).
A part whose parent did not hand the folder over (the parent's step failed, or a developer's single-map call) exports as before, so a door
is never left without its picture because of this.
usage: python -m pytest tools/letsgo/test_door_pictures_once.py
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import door_panels as dp  # noqa: E402
import import_letsgo_field as f  # noqa: E402

ENVS = ('FR3D_LETSGO_FIELD_BASE', f.DOOR_PICTURES_ENV) if hasattr(f, 'DOOR_PICTURES_ENV') else ('FR3D_LETSGO_FIELD_BASE', 'FR3D_LETSGO_DOOR_PICTURES')


class Run:
    """The environment of one process, the export counted and made to write its folder (or to fail)."""

    def __init__(self, env, fail=False):
        self.env, self.fail, self.calls = env, fail, []

    def __enter__(self):
        self.saved = {k: os.environ.pop(k, None) for k in ENVS}
        os.environ.update(self.env)
        self.real = dp.export_textures

        def export(romfs, texdir):
            self.calls.append(texdir)
            if self.fail:
                raise OSError('a picture cannot be read')
            os.makedirs(texdir, exist_ok=True)
        dp.export_textures = export
        return self

    def __exit__(self, *a):
        dp.export_textures = self.real
        for k, v in self.saved.items():
            os.environ.pop(k, None)
            if v is not None:
                os.environ[k] = v


def test_a_part_with_a_work_folder_of_its_own_reads_the_parents_pictures_and_exports_nothing():
    with tempfile.TemporaryDirectory() as parent_work, tempfile.TemporaryDirectory() as part_work:
        with Run({}) as parent:
            f.export_door_pictures('romfs', parent_work, [].append, parent=True)
            a = os.path.join(parent_work, 'tex', 'doors')
            assert parent.calls == [a]
            handed = {k: os.environ[k] for k in ENVS if k in os.environ}
        # a part of that run: its own work folder (FR3D_LETSGO_WORK = part_work), the parent's environment and its base
        with Run(dict(handed, FR3D_LETSGO_FIELD_BASE='3')) as part:
            f.export_door_pictures('romfs', part_work, [].append)
            assert part.calls == [], 'the parent made the pictures: the part does not make them again'
            assert f.door_pictures_dir(part_work) == a, 'and reads them from the parent\'s folder'
            # the door of a map made in that part is made from the parent's folder, and nothing is written to the part's own
            seen = []
            real = f.door_panels.export_models
            f.door_panels.export_models = lambda romfs, texdir, out, names, prefix='': seen.append(texdir) or {names[0]: {}}
            try:
                models = f.Models('romfs', part_work)
                models.door_model('town', 'door_a')
            finally:
                f.door_panels.export_models = real
            assert seen == [a], seen
            assert not os.path.exists(os.path.join(part_work, 'tex', 'doors'))


def test_a_part_without_the_parents_folder_exports_into_its_own_as_before():
    with tempfile.TemporaryDirectory() as work:
        with Run({'FR3D_LETSGO_FIELD_BASE': '3'}) as part:      # the parent's step failed: nothing handed over
            f.export_door_pictures('romfs', work, [].append)
            own = os.path.join(work, 'tex', 'doors')
            assert part.calls == [own] and f.door_pictures_dir(work) == own
        with Run({}) as single:      # a developer's single-map call
            f.export_door_pictures('romfs', work, [].append)
            assert len(single.calls) == 1


def test_a_failed_parent_hands_nothing_and_the_failure_stays_one_line():
    with tempfile.TemporaryDirectory() as work:
        with Run({}, fail=True):
            log = []
            f.export_door_pictures('romfs', work, log.append, parent=True)
            assert len(log) == 1 and 'exporting the door pictures failed, so no door panels' in log[0], log
            assert f.DOOR_PICTURES_ENV not in os.environ, 'a failed step is not handed to the parts'


def test_a_folder_an_outer_run_left_is_cleared_by_the_parent_and_not_taken_by_a_single_call():
    with tempfile.TemporaryDirectory() as work, tempfile.TemporaryDirectory() as old:
        left = os.path.join(old, 'tex', 'doors')
        os.makedirs(left)
        # a single-map call (no base) with a folder named in its environment: its own folder, not the named one
        with Run({f.DOOR_PICTURES_ENV: left}) as single:
            assert f.door_pictures_dir(work) == os.path.join(work, 'tex', 'doors')
        # a parent clears it before its export; when its own step fails nothing is named
        with Run({f.DOOR_PICTURES_ENV: left}, fail=True):
            f.export_door_pictures('romfs', work, [].append, parent=True)
            assert f.DOOR_PICTURES_ENV not in os.environ
