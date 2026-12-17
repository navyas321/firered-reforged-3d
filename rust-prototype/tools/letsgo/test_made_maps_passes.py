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
        self.saved = (f.world, f.wall_faces.write_walls, f.prop_blocks.write_blocks, f.wet_rules.apply, f.wet_rules.record_tops)
        f.world = lambda: c.made_up_world()
        f.wall_faces.write_walls = self.write_walls
        f.prop_blocks.write_blocks = lambda *a, **k: None
        f.wet_rules.apply = lambda out, mid, fm, log=print, maps=None: self.water.append(mid) or False
        f.wet_rules.record_tops = self.record_tops
        return self

    def __exit__(self, *a):
        f.world, f.wall_faces.write_walls, f.prop_blocks.write_blocks, f.wet_rules.apply, f.wet_rules.record_tops = self.saved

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
