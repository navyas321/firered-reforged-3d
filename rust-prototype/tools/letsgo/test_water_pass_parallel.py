"""water-pass-parallel: the wet rules and the walls of each map go through the importer's ordered pool. Made-up maps and stand-in rules, no game files."""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_letsgo_field as imp  # noqa: E402
import par  # noqa: E402
import wet_rules  # noqa: E402

MAPS = {m: dict(tiles=['..'], connections=[]) for m in ('a', 'b', 'c')}


@pytest.fixture
def folder(tmp_path, monkeypatch):
    out = str(tmp_path)
    json.dump({m: dict(scenes=[], tag=m) for m in MAPS}, open(os.path.join(out, 'scenery.json'), 'w'))
    for m in MAPS:
        json.dump(dict(res=1, grid=[[0.0]]), open(os.path.join(out, m + '_height.json'), 'w'))
    monkeypatch.setattr(imp, 'world', lambda: MAPS)
    monkeypatch.setattr(imp, 'one_level_per_body', lambda *a, **k: None)
    monkeypatch.setattr(par, 'workers', lambda units=None, memory_each=0: 1)      # the units run here, one after another: the stand-ins below see them
    touched = []
    seen_manifests = []

    def apply(out_, mid, fm, log=print, maps=None, ponds=None, lap=None):
        path = os.path.join(out_, wet_rules.MANIFEST)
        seen_manifests.append(wet_rules.MANIFEST)
        m = json.load(open(path))
        assert list(m) == [mid], 'the map reads a manifest that holds its own entry only'
        m[mid]['wet'] = mid.upper()
        json.dump(m, open(path, 'w'))
        touched.append(path)
        log(f'{mid}: wet')
        if mid == fail_on[0]:
            raise ValueError('boom ' + mid)
        return True

    fail_on = [None]
    monkeypatch.setattr(wet_rules, 'apply', apply)
    monkeypatch.setattr(wet_rules, 'record_tops', lambda out_, mid, fm, log=print: log(f'{mid}: tops'))
    return out, touched, seen_manifests, fail_on


def manifest(out):
    return json.load(open(os.path.join(out, 'scenery.json')))


def test_every_map_gets_its_own_result_in_the_one_manifest(folder):
    out, touched, seen, _ = folder
    lines, said = [], []
    imp.water_pass(out, log=lines.append)
    m = manifest(out)
    assert {k: v['wet'] for k, v in m.items()} == {'a': 'A', 'b': 'B', 'c': 'C'}
    assert list(m) == ['a', 'b', 'c'], 'scenery.json keeps its order'
    assert sorted(x for x in lines if not x.startswith('field clock: ')) == ['a: tops', 'a: wet', 'b: tops', 'b: wet', 'c: tops', 'c: wet']      # (the pass's own steps say their clock too)
    assert not [f for f in os.listdir(out) if f.startswith('scenery-wet-')], 'the private manifests are removed'
    assert wet_rules.MANIFEST == 'scenery.json'


def test_the_islands_foam_is_frozen_only_in_a_run_that_makes_an_island_or_pallet(folder, monkeypatch):
    out, _, _, _ = folder
    frozen = []
    monkeypatch.setattr(wet_rules, 'freeze_sevii_donor', lambda out_, log=print: frozen.append(out_))
    imp.water_pass(out, log=lambda s: None)
    assert not frozen, 'no island and no Pallet: nothing is frozen and nothing is said'
    m = manifest(out)
    m['b']['sevii'] = dict(donor='x/y')
    json.dump(m, open(os.path.join(out, 'scenery.json'), 'w'))
    imp.water_pass(out, log=lambda s: None, mids=['a'])
    assert not frozen, 'the island is not in this run'
    imp.water_pass(out, log=lambda s: None)
    assert frozen == [out]


def test_two_maps_never_write_one_file(folder):
    out, touched, seen, _ = folder
    imp.water_pass(out, log=lambda s: None)
    assert len(set(touched)) == len(touched) == 3, touched
    assert all(os.path.basename(t) == f'scenery-wet-{os.path.basename(t)[12:-5]}.json' for t in touched)
    assert os.path.join(out, 'scenery.json') not in touched, 'no map writes the shared manifest'


def test_the_result_does_not_depend_on_the_order_the_maps_run_in(folder):
    out, touched, seen, _ = folder
    imp.water_pass(out, log=lambda s: None, mids=['a', 'b', 'c'])
    one = manifest(out)
    json.dump({m: dict(scenes=[], tag=m) for m in ('c', 'a', 'b')}, open(os.path.join(out, 'scenery.json'), 'w'))
    imp.water_pass(out, log=lambda s: None)
    two = manifest(out)
    assert {k: v for k, v in one.items()} == {k: v for k, v in two.items()}


def test_a_map_that_fails_stops_only_itself_and_the_pass_goes_on(folder):
    # changed by stop-named-not-fatal: a map whose own wet rule raises used to end the pass (ValueError raised here, the manifest as it was);
    # it is now named at the end, keeps its entry and files, and the other maps are made (test_stopped.py has the files side)
    import stopped
    stopped.STOPPED.clear()
    out, touched, seen, fail_on = folder
    fail_on[0] = 'b'
    before = json.load(open(os.path.join(out, 'scenery.json')))
    imp.water_pass(out, log=lambda s: None)
    after = json.load(open(os.path.join(out, 'scenery.json')))
    assert after['b'] == before['b'], 'the stopped map keeps its entry'
    assert [m for m, _, _ in stopped.STOPPED] == ['b'] and 'boom b' in stopped.STOPPED[0][2]
    assert wet_rules.MANIFEST == 'scenery.json', 'a failed map does not leave a worker pointed at a private manifest'
    stopped.STOPPED.clear()


def test_the_progress_lines_count_to_n_of_n(folder, capsys):
    out, *_ = folder
    imp.water_pass(out, log=lambda s: None)
    lines = [l for l in capsys.readouterr().out.splitlines() if l.startswith('field: wet rules') and ' of ' in l]
    assert lines == ['field: wet rules a (1 of 3)', 'field: wet rules b (2 of 3)', 'field: wet rules c (3 of 3)']


def test_the_walls_of_each_map_go_through_the_pool_and_say_their_lines(tmp_path, monkeypatch, capsys):
    out = str(tmp_path)
    json.dump({m: dict(scenes=[]) for m in MAPS}, open(os.path.join(out, 'scenery.json'), 'w'))
    for m in MAPS:
        json.dump(dict(res=1, grid=[[0.0]]), open(os.path.join(out, m + '_height.json'), 'w'))
    monkeypatch.setattr(imp, 'world', lambda: MAPS)
    monkeypatch.setattr(par, 'workers', lambda units=None, memory_each=0: 1)
    written = []
    monkeypatch.setattr(imp.wall_faces, 'write_walls', lambda out_, mid, entry, fm, ground, bc: written.append(mid) or [(1, 1)])
    monkeypatch.setattr(imp, 'walls_without_no_cube', lambda out_, mid, cells, hj: cells)
    monkeypatch.setattr(imp.prop_blocks, 'write_blocks', lambda out_, mid, entry, fm, log: written.append(mid + '-blocks'))
    lines = []
    imp.write_walls(out, log=lines.append)
    assert written == ['a', 'a-blocks', 'b', 'b-blocks', 'c', 'c-blocks']
    assert len(lines) == 3 and all('blocked cells with a side nothing shows' in l for l in lines)
    walls = [l for l in capsys.readouterr().out.splitlines() if l.startswith('field: walls')]
    assert walls == ['field: walls a (1 of 3)', 'field: walls b (2 of 3)', 'field: walls c (3 of 3)']


def test_a_worker_takes_this_folders_importer_with_the_released_one_ahead_on_the_path(tmp_path, monkeypatch):
    """The released importer has a module of the same name: with its folder first on the path the workers imported it and died at start (12-21)."""
    monkeypatch.setattr(sys, 'path', [os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'letsgo_released')] + sys.path)
    before = list(sys.path)
    test_two_real_worker_processes_run_the_real_wet_rules_over_made_up_maps(tmp_path, monkeypatch)
    assert sys.path == before


def test_two_real_worker_processes_run_the_real_wet_rules_over_made_up_maps(tmp_path, monkeypatch):
    """The pool really spawns (no stand-ins: they cannot cross into a worker): each worker gets the parent's world table, runs wet_unit, and the entries come back."""
    out = str(tmp_path)
    maps = {m: dict(id=m, tiles=['..', '..'], connections=[], warps=[]) for m in ('a', 'b')}
    json.dump({m: dict(scenes=[]) for m in maps}, open(os.path.join(out, 'scenery.json'), 'w'))
    for m in maps:
        json.dump(dict(res=1, grid=[[0.0, 0.0], [0.0, 0.0]], holes=['00', '00'], ponds=[]), open(os.path.join(out, m + '_height.json'), 'w'))
    monkeypatch.setattr(imp, 'world', lambda: maps)
    monkeypatch.setattr(imp, 'one_level_per_body', lambda *a, **k: None)
    monkeypatch.setattr(par, 'workers', lambda units=None, memory_each=0: 2)
    lines = []
    imp.water_pass(out, log=lines.append)
    assert sorted(manifest(out)) == ['a', 'b']
    assert not [f for f in os.listdir(out) if f.startswith('scenery-wet-')]


def test_each_maps_wet_rules_write_a_profile_file_when_asked_and_none_when_not(tmp_path, monkeypatch):
    """FR3D_PROFILE_PARTS=<dir>: a worker's wet rules for each map are one cProfile file `wet-<map>-<pid>.prof`, so the water pass's own time can be read;
    unset, nothing is written and the made files are the same."""
    maps = {m: dict(id=m, tiles=['..', '..'], connections=[], warps=[]) for m in ('a', 'b')}
    monkeypatch.setattr(imp, 'world', lambda: maps)
    monkeypatch.setattr(imp, 'one_level_per_body', lambda *a, **k: None)
    monkeypatch.setattr(par, 'workers', lambda units=None, memory_each=0: 2)
    made = {}
    for name in ('plain', 'profiled'):
        out = tmp_path / name
        out.mkdir()
        json.dump({m: dict(scenes=[]) for m in maps}, open(out / 'scenery.json', 'w'))
        for m in maps:
            json.dump(dict(res=1, grid=[[0.0, 0.0], [0.0, 0.0]], holes=['00', '00'], ponds=[]), open(out / (m + '_height.json'), 'w'))
        if name == 'profiled':
            monkeypatch.setenv('FR3D_PROFILE_PARTS', str(tmp_path / 'prof'))
        else:
            monkeypatch.delenv('FR3D_PROFILE_PARTS', raising=False)
        imp.water_pass(str(out), log=lambda l: None)
        made[name] = {f: (out / f).read_bytes() for f in sorted(os.listdir(out))}
    assert sorted(p.name.split('-')[1] for p in (tmp_path / 'prof').glob('wet-*.prof')) == ['a', 'b']
    assert made['plain'] == made['profiled']
