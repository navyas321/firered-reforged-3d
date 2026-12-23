"""The passes over `out` after the parts (write_walls, water_pass with record_tops) run only over the maps this run made (made_maps).

Fixture of test_field_cascade (n above r1 above r2, w takes fills from n, x unrelated): n is named, r1 r2 w are its readers, x is unrelated.
Each pass of a map reads only that map's own files (wall_faces.write_walls, prop_blocks.write_blocks, wet_rules.apply, record_tops), so the
passes are stood in for by functions of the map's own scene file; the test checks the files are byte for byte those of a run whose passes
visit every map, that the unrelated map's files are the base's, and that the passes visit nothing else.
"""
import os
import re
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_letsgo_field as f  # noqa: E402
import test_field_cascade as c  # noqa: E402


class Passes:
    """Stand-ins that write, per map, a file made of that map's own scene file: `<map>_walls.json`, and the water pass's `<map>_tops`."""

    def __init__(self):
        self.walls, self.water = [], []

    def __enter__(self):
        self.saved = (f.world, f.wall_faces.write_walls, f.prop_blocks.write_blocks, f.wet_rules.apply, f.wet_rules.record_tops, f.par.workers, f.hung_layers.apply, f.low_over_walked.apply)
        f.low_over_walked.apply = lambda *a, **k: False
        f.hung_layers.apply = lambda *a, **k: False      # (it reads the scenes, which here are no real files)
        f.world = lambda: c.made_up_world()
        # water-pass-parallel: the passes go through the importer's pool; these stand-ins live in this process, so the pool runs its units here, one after another
        f.par.workers = lambda units=None, memory_each=0: 1
        f.wall_faces.write_walls = self.write_walls
        f.prop_blocks.write_blocks = lambda *a, **k: None
        f.wet_rules.apply = lambda out, mid, fm, log=print, maps=None, ponds=None, lap=None: self.water.append(mid) or False
        f.wet_rules.record_tops = self.record_tops
        return self

    def __exit__(self, *a):
        f.world, f.wall_faces.write_walls, f.prop_blocks.write_blocks, f.wet_rules.apply, f.wet_rules.record_tops, f.par.workers, f.hung_layers.apply, f.low_over_walked.apply = self.saved

    def write_walls(self, out, mid, entry, fm, sample, bridge):
        self.walls.append(mid)
        own = open(os.path.join(out, mid + '_0.glb'), 'rb').read()
        open(os.path.join(out, mid + '_walls.json'), 'wb').write(b'walls of ' + own)
        return []

    def record_tops(self, out, mid, fm, log=print):
        own = open(os.path.join(out, mid + '_0.glb'), 'rb').read()
        open(os.path.join(out, mid + '_tops'), 'wb').write(b'tops of ' + own)
        return True


def run(base, mids_of):
    """An update of a copy of `base` naming n (the cascade as in main), then the two passes over `mids_of(cascade, named)`.
    Returns (files, walls visited, water visited, base files)."""
    with c.MadeUpTable() as maps, Passes() as p:
        root = tempfile.mkdtemp()
        try:
            out, work = os.path.join(root, 'out'), os.path.join(root, 'work')
            shutil.copytree(base, out)
            os.makedirs(work)
            named, readers = f.update_plan(out, ['n'], c.ORDER, maps)
            run_ = f.with_dependents(named, c.ORDER, maps)
            casc = f.Cascade(out, work, maps, named, readers, c.ORDER, log=lambda *a: None)
            casc.keep_before()
            f.clear_maps(out, named)
            casc.hold()
            source = dict(c.SOURCE, n=dict(c.SOURCE['n'], bottom=5.0))      # n's bottom row changes: r1 reads it (and r2 reads r1's); w takes fills from n's kept file only, x reads nothing
            made = []
            for m in run_:
                if casc.keep([m], set(made)) is not None:
                    continue
                c.make(m, out, source, maps)
                made.append(m)
            casc.finish()
            mids = mids_of(casc, run_)
            f.write_walls(out, mids)
            f.water_pass(out, mids=mids)
            assert not f.stopped.STOPPED, f.stopped.STOPPED[:2]      # a pass that reads these made-up files and stops a map fails here, not in a later test
            return c.folder(out), p.walls, p.water, made
        finally:
            shutil.rmtree(root)


def full_base(d, maps):
    """What a whole run leaves: every map made, and every pass run over every map."""
    c.base_folder(d, maps)
    with Passes():
        f.write_walls(d)
        f.water_pass(d)


def test_passes_over_only_the_made_maps_give_the_files_of_passes_over_every_map():
    with c.MadeUpTable() as maps, tempfile.TemporaryDirectory() as base:
        full_base(base, maps)
        base_files = c.folder(base)
        old, walls_old, water_old, made = run(base, lambda casc, run_: None)                       # the passes over every map (before)
        new, walls_new, water_new, made_new = run(base, lambda casc, run_: f.made_maps(['n'], casc, False))
    assert made == made_new and made == ['n', 'r1', 'r2'], 'n named, r1 and r2 read its changed heights, w (fills only) and x are kept: %s' % made
    assert new == old, 'every file the same: %s' % sorted(k for k in set(new) | set(old) if new.get(k) != old.get(k))
    assert sorted(walls_old) == sorted(water_old) == sorted(c.ORDER), 'the old passes visit every map'
    assert sorted(walls_new) == sorted(water_new) == ['n', 'r1', 'r2'], 'the new passes visit the made maps only, no kept reader and no unrelated map: %s' % walls_new
    for k in new:        # the unrelated map and the kept reader w: the base's bytes
        if k.startswith(('x_', 'w_')):
            assert new[k] == base_files[k], k


def test_a_run_that_names_no_map_makes_every_map_and_skips_none():
    # A first-ever import (no base files) or a whole run names no map: made_maps is None, and write_walls / water_pass take None as every map.
    assert f.made_maps([], None, True) is None
    assert f.made_maps(None, None, False) is None
    with c.MadeUpTable() as maps, tempfile.TemporaryDirectory() as d, Passes() as p:
        c.base_folder(d, maps)
        f.write_walls(d, f.made_maps([], None, False))
        f.water_pass(d, mids=f.made_maps([], None, False))
        assert sorted(p.walls) == sorted(p.water) == sorted(c.ORDER)


def test_a_run_that_made_the_released_maps_has_them_among_the_made():
    made = f.made_maps(['pallet'], None, True)
    released = sorted(m for m, v in f.MAPS.items() if v.get('released'))
    assert released and set(released) <= set(made) and 'pallet' in made
    assert f.made_maps(['route18'], None, False) == ['route18']


def test_a_kept_reader_has_no_walls_written_so_one_worker_and_several_give_one_output():
    # Review of #1248: with several workers a kept reader's walls used to be written as it was put back (Cascade.walls); with one worker not. A kept
    # reader comes back with the folder's files in both. Cascade.keep runs in both paths; no pass runs here, so nothing may have written walls.
    with c.MadeUpTable() as maps, tempfile.TemporaryDirectory() as base:
        full_base(base, maps)
        base_files = c.folder(base)
        files, walls, water, made = run(base, lambda casc, run_: [])
    assert made == ['n', 'r1', 'r2'] and walls == [] and water == [], 'the kept readers w and x wrote or visited nothing: %s %s' % (walls, water)
    for k in files:
        if k.startswith(('x_', 'w_')):
            assert files[k] == base_files[k], k
    assert not hasattr(f.Cascade, 'walls') and 'walls' not in f.Cascade.__init__.__code__.co_varnames


def _real_wet_map(folder, mid):
    """A small real map of the water pass (the real wet_rules.apply): ground over four cells, a pond of one water cell the ground stands above."""
    import json
    import test_wet_rules as w
    work = tempfile.mkdtemp()
    tiles = ['..W..']
    grid = [[0.0] * 7]
    ground = w.ground_scene(work, range(5), grid)
    water = w.water_scene(work, [3], -0.5)
    os.replace(ground, os.path.join(folder, mid + '_ground.glb'))
    os.replace(water, os.path.join(folder, mid + '_sea.glb'))
    shutil.rmtree(work)
    json.dump(dict(res=1, width=5, height=1, grid=grid, ponds=[dict(level=-0.12, cells=[[2, 0]])], buildings=[]), open(os.path.join(folder, mid + '_height.json'), 'w'))
    return dict(path=None), w.fm_of(tiles)


def test_the_real_water_pass_over_the_made_map_only_edits_it_and_both_orders_agree():
    # The real functions (wet_rules.apply, record_tops) on a small real folder of two identical maps a and b: the pass over a edits a and leaves b's
    # bytes; the pass over every map edits both the same way. (The stand-in test above proves the wiring; this one proves what the pass does.)
    import json
    with tempfile.TemporaryDirectory() as d:
        fms = {}
        manifest = {}
        for mid in ('a', 'b'):
            _, fms[mid] = _real_wet_map(d, mid)
            manifest[mid] = dict(scenes=[dict(path='letsgo/%s_ground.glb' % mid), dict(path='letsgo/%s_sea.glb' % mid)])
        json.dump(manifest, open(os.path.join(d, 'scenery.json'), 'w'))
        saved = f.world
        f.world = lambda: fms
        try:
            before = c.folder(d)
            f.water_pass(d, mids=['a'], log=lambda *a: None)
            only_a = c.folder(d)
            assert only_a != before, 'the pass changed something on a'
            changed = sorted(k for k in only_a if only_a[k] != before.get(k))
            assert changed and all(k.startswith('a_') or k == 'scenery.json' for k in changed), changed
            assert all(only_a[k] == before[k] for k in before if k.startswith('b_')), 'b is as it was'
            f.water_pass(d, mids=None, log=lambda *a: None)
            both = c.folder(d)
            assert all(both[k] == only_a[k] for k in only_a if k.startswith('a_')), 'a again: nothing left to cut, the same bytes'
        finally:
            f.world = saved


def test_a_named_released_map_has_itself_and_every_released_map_among_the_made():
    released = sorted(m for m, v in f.MAPS.items() if v.get('released'))
    assert 'pallet' in released
    made = f.made_maps(['pallet'], None, True)
    assert made == sorted(set(released) | {'pallet'})
    assert f.made_maps(['pallet'], None, False) == ['pallet'], 'the released importer did not run: only the named map'


def test_main_never_widens_the_passes_again():
    # A later change that calls write_walls or water_pass over every map from main fails here: each call in main passes the made maps.
    src = open(os.path.join(HERE, 'import_letsgo_field.py'), encoding='utf-8').read()
    body = src[src.index('def main(romfs, out, work'):src.index("if __name__ == '__main__':")]
    for call in re.findall(r'\n\s+(?:write_walls|water_pass)\([^\n]*', body):
        if call.lstrip().startswith('write_walls(out, made_here('):      # a part's own maps
            continue
        assert re.search(r'write_walls\(out, [^l]|mids=', call), 'main runs a pass over every map: %s' % call.strip()


if __name__ == '__main__':
    import pytest
    sys.exit(pytest.main([__file__, '-q', '-p', 'no:cacheprovider']))
