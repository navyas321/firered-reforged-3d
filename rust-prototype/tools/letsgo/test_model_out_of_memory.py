"""A Pokemon, a person, a thing, an effect or an item whose making runs out of memory is made again alone (par.run_ordered's again_alone); a
second time the stage ends with an error that names it, so Setup does not end as a success without it, and the next run makes it. Each importer is run on
made-up files, as in test_model_goes_on.py; the process that makes one again is stood in for by one that runs here, but for the last test."""
import concurrent.futures
import contextlib
import os

import numpy as np
import pytest

import model_records
import par
import test_model_goes_on as made_up
from test_model_goes_on import effects, items, people, pokemon, things


@pytest.fixture(autouse=True)
def one_core(monkeypatch):
    monkeypatch.setenv('FR3D_LETSGO_GOES_ON', '1')
    monkeypatch.setenv('FR3D_IMPORT_WORKERS', '1')

    class Here:
        def submit(self, func, *args):
            future = concurrent.futures.Future()
            try:
                future.set_result(func(*args))
            except BaseException as e:  # noqa: BLE001
                future.set_exception(e)
            return future

    @contextlib.contextmanager
    def pool(n, *a, **kw):
        yield Here()
    monkeypatch.setattr(par, 'pool', pool)


def short_of_memory(monkeypatch, owner, name, of, times):
    """`owner.name` raises MemoryError the first `times` calls whose arguments hold `of`."""
    real, left = getattr(owner, name), [times]

    def flaky(*args, **kw):
        if left[0] and of in repr(args):
            left[0] -= 1
            raise MemoryError()
        return real(*args, **kw)
    monkeypatch.setattr(owner, name, flaky)


def records(folder):
    return sorted(os.listdir(os.path.join(str(folder), '.made')))


# ---------------------------------------------------------------- each importer, once and twice

def run_pokemon(monkeypatch, root, times):
    made_up.pokemon_world(monkeypatch, root)
    short_of_memory(monkeypatch, pokemon.char2glb, 'convert', 'bb', times)
    pokemon.main('romfs')
    return [e['key'] for e in made_up.manifest(str(root / 'assets' / 'models'))]


def run_people(monkeypatch, root, times):
    made_up.people_world(monkeypatch, root)
    short_of_memory(monkeypatch, people.char2glb, 'convert', 'tr0002_00', times)
    people.main('romfs')
    return sorted(e['key'] for e in made_up.manifest(str(root / 'assets' / 'models')))


def run_things(monkeypatch, root, times):
    _, romfs = made_up.things_world(monkeypatch, root)
    short_of_memory(monkeypatch, things.import_letsgo_kit, 'whole_model', things.THINGS[1][1], times)
    things.main(romfs)
    return sorted(e['key'] for e in made_up.manifest(str(root / 'assets' / 'models')))


def run_effect_models(monkeypatch, root, times):
    made_up.effects_world(monkeypatch, root)
    short_of_memory(monkeypatch, effects, 'convert_model', 'bb', times)
    made, _, _ = effects.build('romfs', str(root / 'letsgo_effects'))
    assert made['models_not_made'] == []
    return sorted(made['models'])


def run_effect_pictures(monkeypatch, root, times):
    import bntx
    monkeypatch.setattr(bntx, 'to_image', lambda t: made_up.Picture(made_up.Converter(), t['name']))
    short_of_memory(monkeypatch, bntx, 'to_image', "'q'", times)
    out = str(root / 'letsgo_effects' / 'pictures')
    os.makedirs(out, exist_ok=True)
    r = dict(bntx=(0, 1), pictures={n: dict(w=1, h=1, fmt=1, size=1, mip0=0, block_h=1) for n in ('p', 'q')})
    saved = {}
    effects.export_pictures(b'x', r, {('p', ''), ('q', '')}, out, {}, saved)
    return sorted(k for k, v in saved.items() if v)


def run_items(monkeypatch, root, times):
    made_up.items_world(monkeypatch, root)
    import bntx
    short_of_memory(monkeypatch, bntx, 'to_image', "'two'", times)
    return sorted(items.run(str(root / 'romfs'), str(root / 'assets')))


CASES = [
    (run_pokemon, ['aa', 'bb', 'cc'], 'lg-bb', ('assets', 'models'), 'lg-aa.json'),
    (run_people, ['red', 'tr0002_00', 'tr0003_00'], 'lg-tr0002_00', ('assets', 'models'), 'lg-red.json'),
    (run_things, None, 'thing_amber', ('assets', 'models'), 'lg-thing_fossil'),
    (run_effect_models, ['aa', 'bb', 'cc'], 'bb', ('letsgo_effects',), 'lg-aa.json'),
    (run_effect_pictures, ['p', 'q'], 'q', ('letsgo_effects',), 'lg-picture-p.json'),
    (run_items, ['one', 'three', 'two'], 'two', ('assets', 'letsgo_items'), 'lg-one.json'),
]
IDS = [c[0].__name__[4:] for c in CASES]


@pytest.mark.parametrize('run, whole, name, folder, record', CASES, ids=IDS)
def test_out_of_memory_once_the_model_is_there_at_the_end(tmp_path, monkeypatch, run, whole, name, folder, record):
    got = run(monkeypatch, tmp_path, 1)
    assert got == whole if whole else len(got) == len(things.THINGS), got


@pytest.mark.parametrize('run, whole, name, folder, record', CASES, ids=IDS)
def test_out_of_memory_twice_the_stage_fails_naming_it_and_keeps_what_was_made(tmp_path, monkeypatch, run, whole, name, folder, record):
    with pytest.raises(MemoryError, match=name):
        run(monkeypatch, tmp_path, 2)
    held = records(tmp_path.joinpath(*folder))
    assert any(f.startswith(record) for f in held), held


# ---------------------------------------------------------------- the real second process

def once_short(marker):
    if not os.path.exists(marker):
        open(marker, 'w').close()
        raise MemoryError()
    return os.getpid()


def test_the_one_made_again_is_made_in_a_process_of_its_own(tmp_path, monkeypatch):
    monkeypatch.undo()
    assert model_records.alone('a-model', once_short, str(tmp_path / 'tried')) != os.getpid()
