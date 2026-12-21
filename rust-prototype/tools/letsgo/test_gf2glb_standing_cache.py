"""gf2glb: the standing triangles of a mesh are listed once (`whole_standing`), the crown owners and tree ids are what they were, and no cache keeps a mesh past its map.

usage: python -m pytest tools/letsgo/test_gf2glb_standing_cache.py
The fixture is the batched forest of test_tree_crowns (Let's Go's own layout: trunks first, then crowns), as gf2glb reads a mesh."""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gf2glb  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import scenery_kinds  # noqa: E402
import test_tree_crowns as T  # noqa: E402
import tree_crowns  # noqa: E402


def forest():
    """(m, mesh, cols): a mesh of four placed trees as gf2glb.standing_tris reads it, its decoded columns put where gf2glb.decoded finds them."""
    trees = [T.place_tree(T.tree_shape(), yaw, at) for yaw, at in T.FOREST]
    tris, cols, _ = T.batch(trees)
    names = sorted({t[0] for t in tris})
    shaders = {T.TRUNK: T.TRUNK_SHADER, T.CROWN: T.CROWN_SHADER}
    m = dict(materials=[dict(name=n, shader=shaders[n]) for n in names])
    mesh = dict(polys=[dict(material=i, faces=[v for mt, _, t in tris if mt == n for v in t]) for i, n in enumerate(names)])
    gf2glb.clear_caches()
    gf2glb._DECODED[id(mesh)] = (mesh, None, cols)
    return m, mesh, cols


def test_the_three_results_are_what_the_three_separate_listings_gave():
    m, mesh, cols = forest()
    old_tris = gf2glb.standing_tris(m, mesh, lambda pi, t: True)      # what crown_owners and tree_ids each made
    assert old_tris and all(scenery_kinds.standing_piece(x[0]) for x in old_tris)
    old_owner = tree_crowns.owners([x[:3] for x in old_tris], cols, 'w')
    old_trees = tree_crowns.trees([x[:3] for x in old_tris], cols, old_owner)
    assert old_owner and old_trees
    assert gf2glb.crown_owners(m, mesh, 'w') == old_owner
    assert gf2glb.tree_ids(m, mesh, 'w') == old_trees
    whole, slim = gf2glb.whole_standing(m, mesh)
    assert whole == old_tris and slim == [x[:3] for x in old_tris]
    # convert's own list: nothing taken away and nothing left out is the whole list; with parts taken away and a material left out it is what standing_tris gave then
    for gone0, leave_out in ((set(), None), ({0, 1, 2, 3, 4, 5}, None), (set(), lambda mat: mat['name'] == T.TRUNK), ({0, 3}, lambda mat: mat['name'] == T.CROWN)):
        want = gf2glb.standing_tris(m, mesh, lambda pi, t: mesh['polys'][pi]['faces'][t] not in gone0, leave_out)
        got, got_slim = gf2glb.narrowed_standing(m, mesh, gone0, leave_out)
        assert got == want and got_slim == [x[:3] for x in want], (sorted(gone0), leave_out)
    # the second mesh asked for replaces the first one's lists: one mesh's triangles at a time
    other = dict(polys=list(mesh['polys']))
    gf2glb._DECODED[id(other)] = (other, None, cols)
    gf2glb.whole_standing(m, other)
    assert len(gf2glb._WHOLE) == 1 and gf2glb._WHOLE[0][0] is other


def test_every_cache_is_empty_after_reset_process_state():
    m, mesh, cols = forest()
    gf2glb.crown_owners(m, mesh, 'w')
    gf2glb.tree_ids(m, mesh, 'w')
    assert gf2glb._OWNERS and gf2glb._WHOLE and gf2glb._DECODED, 'the fixture filled the caches'
    models = imp.Models(os.devnull, '.')
    imp.reset_process_state(models, {}, 'viridian', '.', stopped=True)
    for name in ('_FILES', '_MODELS', '_DECODED', '_COMPS', '_CANOPY', '_OWNERS', '_WHOLE'):
        assert not getattr(gf2glb, name), name + ' is empty after a map'


def test_a_battle_arena_is_converted_without_asking_for_crown_owners():
    """0.20.1's Setup stopped at the battle arenas: `convert` asked tree_crowns for the owners of every mesh of every file it made, and an arena's
    trees are not a field's batched forest (TreeCrownUnmatched, btl_N_grass mesh 18). No fill and no census reads an arena, so its importer says
    `crowns=False`, and `convert` asks only when `crowns` is set (its default, for the field's files)."""
    import ast
    import inspect
    assert inspect.signature(gf2glb.convert).parameters['crowns'].default is True
    src = open(os.path.join(HERE, 'import_letsgo_battle.py'), encoding='utf-8').read()
    calls = [c for c in ast.walk(ast.parse(src)) if isinstance(c, ast.Call) and getattr(c.func, 'attr', None) == 'convert']
    assert calls and all(any(k.arg == 'crowns' and getattr(k.value, 'value', None) is False for k in c.keywords) for c in calls)
    body = inspect.getsource(gf2glb.convert)
    assert 'if crowns else {}' in body, 'the owners written into the file are asked for only when `crowns` is set'


def test_the_crown_owners_of_a_mesh_are_searched_once_and_kept(tmp_path, monkeypatch):
    """A field import reads the same forest meshes for map after map: the owners of a mesh are kept in one folder for every process of the import
    (FR3D_CROWN_OWNERS) under a name made of everything the search reads, and read back the same, in the same order; another vertex place is
    another name; without the folder nothing is kept."""
    m, mesh, cols = forest()
    slim = gf2glb.whole_standing(m, mesh)[1]
    searched = tree_crowns.owners(slim, cols, 'w')
    assert searched
    monkeypatch.delenv('FR3D_CROWN_OWNERS', raising=False)
    assert gf2glb.kept_owners(slim, cols, 'w') == searched and not list(tmp_path.iterdir())
    monkeypatch.setenv('FR3D_CROWN_OWNERS', str(tmp_path / 'kept'))
    first = gf2glb.kept_owners(slim, cols, 'w')
    files = list((tmp_path / 'kept').iterdir())
    assert first == searched and list(first.items()) == list(searched.items()) and len(files) == 1
    assert files[0].name == gf2glb.owners_name(slim, cols) + '.json'
    # the second time nothing is searched: the search itself is taken away and the owners still come, in the same order
    monkeypatch.setattr(tree_crowns, 'owners', lambda *a, **k: (_ for _ in ()).throw(AssertionError('searched again')))
    again = gf2glb.kept_owners(slim, cols, 'w')
    assert again == searched and list(again.items()) == list(searched.items())
    # another place of one vertex is another mesh: another name, searched for itself
    moved = dict(cols)
    moved[0] = [tuple(c) for c in cols[0]]
    moved[0][0] = (moved[0][0][0] + 0.25,) + tuple(moved[0][0][1:])
    assert gf2glb.owners_name(slim, moved) != gf2glb.owners_name(slim, cols)
    # a file cut short by a process that died is not read: the search runs (and here says so)
    files[0].write_text('[[1, 2', encoding='ascii')
    try:
        gf2glb.kept_owners(slim, cols, 'w')
        raise SystemExit('a damaged file was read')
    except AssertionError as e:
        assert 'searched again' in str(e)


def test_the_kept_owners_name_reads_the_kinds_table_and_a_naming_failure_only_searches(tmp_path, monkeypatch):
    """The search reads the kinds table (scenery_kinds.TABLE) through scenery_kinds: a changed table is another name. A mesh whose name cannot
    be made is searched as without the folder, never stops the import."""
    m, mesh, cols = forest()
    slim = gf2glb.whole_standing(m, mesh)[1]
    first = gf2glb.owners_name(slim, cols)
    table = tmp_path / 'letsgo_kinds.json'
    table.write_bytes(open(scenery_kinds.TABLE, 'rb').read() + b'\n')
    monkeypatch.setattr(scenery_kinds, 'TABLE', str(table))
    assert gf2glb.owners_name(slim, cols) != first
    monkeypatch.setenv('FR3D_CROWN_OWNERS', str(tmp_path / 'kept'))
    monkeypatch.setattr(gf2glb, 'owners_name', lambda *a: (_ for _ in ()).throw(ValueError('ragged')))
    assert gf2glb.kept_owners(slim, cols, 'w') == tree_crowns.owners(slim, cols, 'w')
    assert not (tmp_path / 'kept').exists()


class _Now:
    """A pool that does each search at once, in this process (the helpers' own processes are spawned only in a real import)."""
    def __init__(self, fail=False):
        self.fail, self.given = fail, []

    def submit(self, fn, *args):
        import concurrent.futures
        self.given.append(args)
        f = concurrent.futures.Future()
        if self.fail:
            f.set_exception(RuntimeError('a helper died'))
        else:
            f.set_result(fn(*args))
        return f


def test_a_helpers_search_is_kept_under_the_name_and_order_the_import_itself_keeps(tmp_path, monkeypatch):
    """prefetch_owners: a helper searches a model's mesh as soon as the model is read and keeps the owners; the import, when it asks, reads the
    same owners in the same order without searching; a mesh with no standing triangles is never given to a helper."""
    m, mesh, cols = forest()
    slim = gf2glb.whole_standing(m, mesh)[1]
    searched = tree_crowns.owners(slim, cols, 'w')
    bare = dict(polys=[dict(material=0, faces=[0, 1, 2])])
    m = dict(m, meshes=[mesh, dict(bare)])
    m['materials'] = m['materials'] + [dict(name='ground01', shader='FieldGroundShader')]
    m['meshes'][1]['polys'][0]['material'] = len(m['materials']) - 1
    monkeypatch.setenv('FR3D_CROWN_OWNERS', str(tmp_path / 'kept'))
    monkeypatch.setattr(gf2glb, 'decode_vertices', lambda me: (len(cols[0]), cols))      # the helper decodes the mesh itself
    pool = _Now()
    monkeypatch.setattr(gf2glb, '_prefetch_pool', lambda: pool)
    gf2glb.prefetch_owners(m)
    assert len(pool.given) == 1, 'only the mesh with trees is searched'
    files = list((tmp_path / 'kept').iterdir())
    assert [f.name for f in files] == [gf2glb.owners_name(slim, cols) + '.json']
    monkeypatch.setattr(tree_crowns, 'owners', lambda *a, **k: (_ for _ in ()).throw(AssertionError('searched again')))
    got = gf2glb.crown_owners(m, mesh, 'w')
    assert got == searched and list(got.items()) == list(searched.items())
    assert not gf2glb._PENDING


def test_a_helper_that_fails_leaves_the_search_to_the_import(tmp_path, monkeypatch):
    """A helper whose search did not end (it died, or the search stops on the mesh) keeps nothing: the import searches the mesh when it asks,
    as without helpers, and a search that stops still stops the import there."""
    m, mesh, cols = forest()
    slim = gf2glb.whole_standing(m, mesh)[1]
    searched = tree_crowns.owners(slim, cols, 'w')
    m = dict(m, meshes=[mesh])
    monkeypatch.setenv('FR3D_CROWN_OWNERS', str(tmp_path / 'kept'))
    pool = _Now(fail=True)
    monkeypatch.setattr(gf2glb, '_prefetch_pool', lambda: pool)
    gf2glb.prefetch_owners(m)
    assert len(pool.given) == 1 and id(mesh) in gf2glb._PENDING
    got = gf2glb.crown_owners(m, mesh, 'w')
    assert got == searched and list(got.items()) == list(searched.items())
    # the helper side itself never raises: a mesh it cannot read is only not kept
    assert gf2glb._search_and_keep(m['materials'], dict(polys=[dict(material=0, faces=[0, 1, 2])]), str(tmp_path / 'kept2')) is False
    assert not (tmp_path / 'kept2').exists()


def test_no_helpers_without_the_folder_or_the_count(monkeypatch):
    """Without FR3D_CROWN_WORKERS (or with 0), or without the kept folder, no pool is made: every mesh is searched in the import's own process."""
    gf2glb.stop_prefetch()
    monkeypatch.delenv('FR3D_CROWN_WORKERS', raising=False)
    monkeypatch.setenv('FR3D_CROWN_OWNERS', 'kept')
    assert gf2glb._prefetch_pool() is None
    gf2glb.stop_prefetch()
    monkeypatch.setenv('FR3D_CROWN_WORKERS', '4')
    monkeypatch.delenv('FR3D_CROWN_OWNERS', raising=False)
    assert gf2glb._prefetch_pool() is None
    gf2glb.stop_prefetch()
    assert not gf2glb._POOL


def asks_for_helpers(_):
    """A pool worker's unit: a model read there asks for the crown helpers (gf2glb.load -> prefetch_owners); whether it got any."""
    pool = gf2glb._prefetch_pool()
    if pool is not None:
        pool.submit(os.getpid).result()
    return pool is not None


def test_a_pool_worker_starts_no_helpers_and_the_pool_ends(tmp_path):
    """A process of an importer's pool (the door table, the released maps' tree cut) that started crown helpers never ended: a worker process
    waits at its end for the processes it started, and those wait for work. The field importer then stood still for ever, no processor used
    (12-21, the third follow-up of the line import, `door table began` its last line). So a pool's worker has no helpers. Real processes, in
    a run of their own with a time limit: the fault is a wait without end."""
    import subprocess
    env = dict(os.environ, FR3D_CROWN_OWNERS=str(tmp_path / 'kept'), FR3D_CROWN_WORKERS='2', PYTHONPATH=HERE)
    code = 'import par, test_gf2glb_standing_cache as t\nif __name__ == "__main__":\n    print(par.run_ordered(t.asks_for_helpers, [1, 2, 3], n=2))\n'
    script = tmp_path / 'run.py'
    script.write_text(code, encoding='utf-8')
    p = subprocess.Popen([sys.executable, str(script)], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        out = p.communicate(timeout=60)[0]
    except subprocess.TimeoutExpired:
        if sys.platform == 'win32':
            subprocess.run(['taskkill', '/T', '/F', '/PID', str(p.pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        else:
            p.kill()
        raise AssertionError('the pool did not end in 60 s: its workers wait for the helpers they started')
    assert p.returncode == 0, out
    assert out.strip().endswith('[False, False, False]'), out
