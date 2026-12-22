"""setup-speed (12-21): the fills' last tier reads the other models of a map's Let's Go area (area_things). In the run of 1.3.2 the 66 maps that did it held 2450 of
the fill step's 2456 seconds: each part process read the same models again. What one process has read is now written into the run's own folder and the others take
it from there."""
import os
import shutil

import pytest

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


def test_an_areas_pictures_are_decoded_once_a_run_and_each_part_has_its_own_copy(tmp_path, monkeypatch):
    """The part processes decoded each area's pictures again, into their own work folders: 889 exports and 1889 s summed over the 1.3.2 run."""
    decoded = []

    def export(data, folder):
        decoded.append(folder)
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, 'a.png'), 'wb') as f:
            f.write(data)
    monkeypatch.setattr(imp.gfpak, 'read', lambda path: [('x', b'BNTXpicture')])
    monkeypatch.setattr(imp.bntx, 'export', export)
    monkeypatch.setenv(imp.AREA_THINGS_ENV, imp.area_things_folder(str(tmp_path)))
    one = imp.Models(str(tmp_path), str(tmp_path / 'one')).texdir('area01')
    with open(os.path.join(one, 'derived.png'), 'wb') as f:      # what a part writes beside the pictures stays its own
        f.write(b'mine')
    two = imp.Models(str(tmp_path), str(tmp_path / 'two')).texdir('area01')
    assert len(decoded) == 1 and one != two
    assert sorted(os.listdir(two)) == ['a.png'] and open(os.path.join(two, 'a.png'), 'rb').read() == b'BNTXpicture'


def test_an_areas_ground_colour_is_measured_once_a_run(tmp_path, monkeypatch):
    measured = []
    monkeypatch.setattr(imp, 'plan', lambda: {'m': [{'area': 'area01', 'model': 'road001_00', 'root': [1.0, 2.0], 'cave': False}]})
    monkeypatch.setattr(imp.world_fit, 'ground_sums', lambda *a, **k: (measured.append(1), ([1.0, 2.0, 3.0], 4.0))[1])
    monkeypatch.setenv(imp.AREA_THINGS_ENV, imp.area_things_folder(str(tmp_path)))

    class Read:
        def get(self, *key):
            return {'m': None, 'texdir': None}
    imp._AREA_GROUND.clear()
    first = imp.area_ground_sums('area01', Read())
    imp._AREA_GROUND.clear()
    assert imp.area_ground_sums('area01', Read()) == first and len(measured) == 1
    imp._AREA_GROUND.clear()


# The shared folder must never stop a map (a player's virus scanner opens every new file): what cannot be read is read from the game, what cannot be written is dropped.
def shared_file(tmp_path, monkeypatch):
    fakes(monkeypatch)
    monkeypatch.setenv(imp.AREA_THINGS_ENV, imp.area_things_folder(str(tmp_path)))
    made = imp.area_things(Models(PARTS), ROW)
    imp._AREA_THINGS.clear()
    [name] = [n for n in os.listdir(os.environ[imp.AREA_THINGS_ENV]) if n.endswith('.pickle')]
    return made, os.path.join(os.environ[imp.AREA_THINGS_ENV], name)


@pytest.mark.parametrize('keep', [0, 1, 7, 40])
def test_a_shared_file_cut_short_gives_the_answer_by_reading(tmp_path, monkeypatch, keep):
    made, path = shared_file(tmp_path, monkeypatch)
    with open(path, 'r+b') as f:
        f.truncate(keep)
    models = Models(PARTS)
    assert imp.area_things(models, ROW) == made and models.reads == 1
    imp._AREA_THINGS.clear()


def held(monkeypatch, module, name, only):
    """`module.name` fails as on a file another program holds, for the paths `only` says."""
    real = getattr(module, name, None) or open

    def fail(*args, **kwargs):
        if only(str(args[0])):
            raise PermissionError(13, 'held by another program', str(args[0]))
        return real(*args, **kwargs)
    monkeypatch.setattr(module, name, fail, raising=False)


def test_a_shared_file_that_cannot_be_opened_gives_the_answer_by_reading(tmp_path, monkeypatch):
    made, path = shared_file(tmp_path, monkeypatch)
    held(monkeypatch, imp, 'open', lambda p: p == path)
    models = Models(PARTS)
    assert imp.area_things(models, ROW) == made and models.reads == 1
    imp._AREA_THINGS.clear()


@pytest.mark.parametrize('step', ['dump', 'move'])
def test_an_answer_that_cannot_be_written_is_dropped_with_its_half_file(tmp_path, monkeypatch, step):
    fakes(monkeypatch)
    monkeypatch.setenv(imp.AREA_THINGS_ENV, imp.area_things_folder(str(tmp_path)))

    def full(*args, **kwargs):
        if step == 'dump':
            args[1].write(b'half')
        raise OSError(28, 'no space left')
    monkeypatch.setattr(imp.pickle if step == 'dump' else imp.os, 'dump' if step == 'dump' else 'replace', full)
    assert imp.area_things(Models(PARTS), ROW)[0], 'the map goes on'
    assert os.listdir(os.environ[imp.AREA_THINGS_ENV]) == []
    imp._AREA_THINGS.clear()


def pictures(monkeypatch, tmp_path):
    def export(data, folder):
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, 'a.png'), 'wb') as f:
            f.write(data)
    monkeypatch.setattr(imp.gfpak, 'read', lambda path: [('x', b'BNTXpicture')])
    monkeypatch.setattr(imp.bntx, 'export', export)
    monkeypatch.setenv(imp.AREA_THINGS_ENV, imp.area_things_folder(str(tmp_path)))
    return lambda work: imp.Models(str(tmp_path), str(tmp_path / work)).texdir('area01')


@pytest.mark.parametrize('to_shared', [True, False])
def test_shared_pictures_that_cannot_be_copied_are_decoded_again(tmp_path, monkeypatch, to_shared):
    texdir = pictures(monkeypatch, tmp_path)
    real = shutil.copytree
    if not to_shared:
        texdir('one')

    def half(src, dst, *a, **k):
        if ('area-things' in str(dst)) == to_shared:
            os.makedirs(dst)
            open(os.path.join(dst, 'half'), 'wb').close()
            raise shutil.Error([(str(src), str(dst), 'held')])
        return real(src, dst, *a, **k)
    monkeypatch.setattr(imp.shutil, 'copytree', half)
    got = texdir('two')
    assert os.listdir(got) == ['a.png'], 'whole, and nothing of the half copy'
    if to_shared:
        assert os.listdir(os.path.join(os.environ[imp.AREA_THINGS_ENV], 'tex')) == [], 'the half copy is gone'
