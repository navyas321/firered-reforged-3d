"""setup-speed (12-21): the fills' last tier reads the other models of a map's Let's Go area (area_things). In the run of 1.3.2 the 66 maps that did it held 2450 of
the fill step's 2456 seconds: each part process read the same models again. What one process has read is now written into the run's own folder and the others take
it from there."""
import os

import import_letsgo_field as imp


class Models:
    def __init__(self, parts):
        self.cache, self.parts, self.reads = {}, parts, 0

    def get(self, *key):
        self.reads += 1
        self.cache[key] = {'key': key}
        return self.cache[key]

    def aparts(self, rec):
        return self.parts

    def light(self, rec):
        return False


ROW = {'area': 'area01', 'model': 'road001_00', 'root': [1.0, 2.0]}
PARTS = [dict(key=(0, 0), kind='tree', centre=(1.5, 2.5), tris=[('leaf', [(0.0, 1.0, 2.0)])]), dict(key=(1, 0), kind='rock', centre=(3.0, 4.0), tris=[])]


def fakes(monkeypatch):
    monkeypatch.setattr(imp.area_rules, 'notice_boards', lambda parts: set())
    monkeypatch.setattr(imp.area_rules, 'things', lambda parts: [p for p in parts if p['kind'] == 'tree'])
    monkeypatch.setattr(imp.area_rules, 'boulders', lambda parts: [p for p in parts if p['kind'] == 'rock'])
    monkeypatch.setattr(imp, 'FILL_KINDS', ('tree',))
    imp._AREA_THINGS.clear()


def test_the_next_process_takes_what_one_has_read(tmp_path, monkeypatch):
    fakes(monkeypatch)
    monkeypatch.setenv(imp.AREA_THINGS_ENV, imp.area_things_folder(str(tmp_path)))
    first = Models(PARTS)
    made = imp.area_things(first, ROW)
    imp._AREA_THINGS.clear()      # a second part's process: nothing read yet
    second = Models(None)
    assert imp.area_things(second, ROW) == made and second.reads == 0 and first.reads == 1
    imp._AREA_THINGS.clear()
    third = Models(PARTS)
    imp.area_things(third, dict(ROW, root=[9.0, 2.0]))      # the same model at another root is another reading
    assert third.reads == 1
    imp._AREA_THINGS.clear()


def test_a_run_starts_with_an_empty_folder_and_without_one_nothing_is_written(tmp_path, monkeypatch):
    fakes(monkeypatch)
    folder = imp.area_things_folder(str(tmp_path))
    open(os.path.join(folder, 'old.pickle'), 'wb').close()
    assert os.listdir(imp.area_things_folder(str(tmp_path))) == [], 'what a run before left (other code, other game files) is never read'
    monkeypatch.delenv(imp.AREA_THINGS_ENV, raising=False)
    models = Models(PARTS)
    imp.area_things(models, ROW)
    assert models.reads == 1 and os.listdir(folder) == []
    imp._AREA_THINGS.clear()
