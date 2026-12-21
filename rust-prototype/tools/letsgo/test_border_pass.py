"""border-pass-silent: the border pass says a counted line per map, hands the maps to the pool largest first with the log in the maps' own order, and reads and
writes each file of a map once for all its neighbours, with the bytes separate writes leave. Made-up maps and stand-in cuts, no game files."""
import builtins
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb_stage  # noqa: E402
import import_letsgo_field as imp  # noqa: E402
import over_neighbour  # noqa: E402
import par  # noqa: E402
import wet_rules  # noqa: E402

NEIGHBOURS = ('n1', 'n2')


def world():
    maps = {m: dict(tiles=['.'], connections=[dict(map=n) for n in NEIGHBOURS]) for m in ('a', 'b')}
    maps.update({n: dict(tiles=['.'], connections=[]) for n in NEIGHBOURS})
    return maps


def setup(tmp_path, monkeypatch, sizes):
    out = str(tmp_path)
    maps_ = world()
    manifest = {}
    for m, size in sizes.items():
        with open(os.path.join(out, m + '_0.glb'), 'wb') as f:
            f.write(b'glTF' + bytes(size))
        json.dump({}, open(os.path.join(out, m + '_height.json'), 'w'))
        manifest[m] = dict(scenes=[dict(path=m + '_0.glb', sha256='old')])
    monkeypatch.setattr(imp, 'MAPS', {})
    monkeypatch.setattr(par, 'workers', lambda units=None, memory_each=0: 1)
    monkeypatch.setattr(over_neighbour, 'Heights', lambda out_: type('H', (), {'get': lambda self, m: {}})())

    def levels(fm, maps, heights, owners=None):
        # one cell per neighbour: (0, 0) is n1's, (1, 0) is n2's
        for cell, nb in (((0, 0), 'n1'), ((1, 0), 'n2')):
            owners[cell] = nb
        return {(0, 0): 0.0, (1, 0): 0.0}

    monkeypatch.setattr(over_neighbour, 'levels', levels)
    monkeypatch.setattr(over_neighbour, 'unconnected_levels', lambda *a, **k: {})

    def cut_ground(path, sub, which=None, **k):
        data = glb_stage.read(path)
        # sea-past-edge: the border pass now makes a second cut per neighbour, of the water sheet (wet_rules.cut_water_over); the stand-in marks it with a letter, so the
        # ground cut's cells are still counted once per neighbour
        glb_stage.write(path, data + (b'w' if which is wet_rules.WATER_SHEET else repr(sorted(sub)).encode()))      # the stand-in cut changes the file, by the cells it was asked for
        return 1

    monkeypatch.setattr(wet_rules, 'cut_ground', cut_ground)
    monkeypatch.setattr(wet_rules, 'take_trees', lambda path, sub, ground, kinds=(): ([], []))
    monkeypatch.setattr(wet_rules, 'GroundAt', lambda files: type('G', (), {'at': lambda self, x, z: []})())
    return out, maps_, manifest


def test_a_counted_line_per_map_and_the_log_in_the_maps_order(tmp_path, monkeypatch):
    out, maps_, manifest = setup(tmp_path, monkeypatch, {'a': 10, 'b': 500})
    said, lines = [], []
    monkeypatch.setattr(imp, 'end_step_line', said.append)
    imp.over_neighbour_pass(out, manifest, maps_, None, log=lines.append)

    assert said == ['field: borders b (1 of 2)', 'field: borders a (2 of 2)'], 'the larger file is handed out first'
    assert [l.split(':')[0] for l in lines] == ['a', 'b'], 'the log is in the maps order whatever the order they were handed out'


def test_one_read_and_one_write_per_file_with_the_bytes_of_separate_writes(tmp_path, monkeypatch):
    out, maps_, manifest = setup(tmp_path, monkeypatch, {'a': 10, 'b': 20})
    start = {m: open(os.path.join(out, m + '_0.glb'), 'rb').read() for m in ('a', 'b')}
    imp.over_neighbour_pass(out, manifest, maps_, None, log=lambda line: None)
    staged = {m: open(os.path.join(out, m + '_0.glb'), 'rb').read() for m in ('a', 'b')}
    # the same maps with nothing held: every cut reads and writes the file itself
    for m, data in start.items():
        open(os.path.join(out, m + '_0.glb'), 'wb').write(data)
    reads = []
    real_open = builtins.open
    monkeypatch.setattr(glb_stage, 'staging', lambda: __import__('contextlib').nullcontext())
    monkeypatch.setattr(imp.glb_stage, 'staging', glb_stage.staging)
    imp.over_neighbour_pass(out, manifest, maps_, None, log=lambda line: None)
    separate = {m: open(os.path.join(out, m + '_0.glb'), 'rb').read() for m in ('a', 'b')}
    assert staged == separate, 'the bytes are the same'
    for m in ('a', 'b'):
        assert staged[m].count(b'[(0, 0)]') == 1 and staged[m].count(b'[(1, 0)]') == 1, 'each neighbour cut once'
    assert manifest['a']['scenes'][0]['sha256'] != 'old'


def test_staging_reads_a_file_from_disk_once_and_writes_it_once(tmp_path):
    path = str(tmp_path / 'f.glb')
    open(path, 'wb').write(b'glTF-one')
    disk = []
    real_open = builtins.open

    def spy(file, mode='r', *a, **k):
        # a write is a new file put in the old one's place (glb_stage.put: `<file>.part`, then os.replace), so a stopped step's hard-linked copy keeps the old bytes
        if os.path.abspath(str(file)) in (os.path.abspath(path), os.path.abspath(path + '.part')):
            disk.append(mode)
        return real_open(file, mode, *a, **k)

    builtins.open = spy
    try:
        with glb_stage.staging():
            for tag in (b'-a', b'-b', b'-c'):
                glb_stage.write(path, glb_stage.read(path) + tag)
    finally:
        builtins.open = real_open
    assert disk == ['rb', 'wb'], disk
    assert open(path, 'rb').read() == b'glTF-one-a-b-c'


def test_the_cut_over_an_unconnected_map_never_cuts_a_tree(tmp_path, monkeypatch):
    """The cut over a map the game shows beside this one without a connection takes every piece there but a tree's parts: a tree goes whole (take_trees) or stands whole. A trunk that
    leaned over such a cell lost the triangles its crown hangs from, and the next reading of the file's trees stopped the whole import (TreeCrownOwner, 1.3.1)."""
    out, maps_, manifest = setup(tmp_path, monkeypatch, {'a': 10})
    monkeypatch.setattr(over_neighbour, 'unconnected_levels', lambda fm, maps, m, owners=None: (owners.__setitem__((5, 5), 'far'), {(5, 5): 0.0})[1])
    asked = {}
    real = wet_rules.cut_ground

    def spy(path, sub, which=None, **k):
        if which is not wet_rules.WATER_SHEET:
            asked[tuple(sorted(sub))] = {n: bool(which(n)) for n in ('tree01_com', 'area02_tree2', 'rock02_com', 'grass01_com')}
        return real(path, sub, which=which, **k)

    monkeypatch.setattr(wet_rules, 'cut_ground', spy)
    imp.over_neighbour_pass(out, manifest, maps_, None, log=lambda line: None)
    assert asked[((5, 5),)] == {'tree01_com': False, 'area02_tree2': False, 'rock02_com': True, 'grass01_com': True}
    assert asked[((0, 0),)]['tree01_com'] is False, 'a connected neighbour never cut a tree'
