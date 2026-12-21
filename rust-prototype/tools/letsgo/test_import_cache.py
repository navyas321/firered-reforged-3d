"""The import cache (import_cache.py): used only when FR3D_LETSGO_CACHE names a folder; a cold run and a warm run make the same bytes; a changed key
recomputes. Run from rust-prototype/tools/letsgo: python -I -m pytest -q test_import_cache.py"""
import os
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_cache  # noqa: E402
import import_letsgo_field as field  # noqa: E402
import door_table_file  # noqa: E402


def _romfs(tmp_path, data=b'x' * 10):
    d = tmp_path / 'romfs' / 'bin' / 'archive' / 'field'
    d.mkdir(parents=True, exist_ok=True)
    (d / 'a.gfpak').write_bytes(data)
    return str(tmp_path / 'romfs')


def _run(monkeypatch, tmp_path, calls, name):
    monkeypatch.setattr(field, 'door_table_in_workers', lambda romfs, work: calls.append(1) or {('a', 'm', (0, 0, 1)): dict(doors=[1.5], boxes=None)})
    monkeypatch.setattr(field, 'Models', lambda romfs, work: None)
    monkeypatch.setattr(field, 'plan', lambda: {'x': [dict(area='a', model='m', root=(0, 0))]})
    work = tmp_path / name
    work.mkdir()
    field.hand_over_doors(str(tmp_path / 'romfs'), str(work), log=lambda *a: None)
    return (work / 'door-table.bin').read_bytes()


def test_with_no_cache_folder_nothing_is_cached_and_the_table_is_computed_each_time(monkeypatch, tmp_path):
    monkeypatch.delenv(import_cache.ENV, raising=False)
    _romfs(tmp_path)
    calls = []
    a = _run(monkeypatch, tmp_path, calls, 'w1')
    b = _run(monkeypatch, tmp_path, calls, 'w2')
    assert len(calls) == 2 and a == b
    assert not [p for p in tmp_path.iterdir() if 'cache' in p.name]


def test_a_warm_cache_gives_the_cold_runs_door_table_byte_for_byte_without_computing(monkeypatch, tmp_path):
    monkeypatch.setenv(import_cache.ENV, str(tmp_path / 'cache'))
    _romfs(tmp_path)
    calls = []
    cold = _run(monkeypatch, tmp_path, calls, 'w1')
    warm = _run(monkeypatch, tmp_path, calls, 'w2')
    assert len(calls) == 1, 'the warm run computed the table again'
    assert cold == warm
    assert door_table_file.read(str(tmp_path / 'w2' / 'door-table.bin')) == {('a', 'm', (0, 0, 1)): dict(doors=[1.5], boxes=None)}


def test_a_changed_game_file_or_changed_table_recomputes(monkeypatch, tmp_path):
    monkeypatch.setenv(import_cache.ENV, str(tmp_path / 'cache'))
    _romfs(tmp_path)
    calls = []
    _run(monkeypatch, tmp_path, calls, 'w1')
    _romfs(tmp_path, data=b'y' * 11)      # a model file of another size: another key
    _run(monkeypatch, tmp_path, calls, 'w2')
    assert len(calls) == 2
    monkeypatch.setattr(field, 'plan', lambda: {'x': [dict(area='a', model='other', root=(0, 0))]})
    monkeypatch.setattr(field, 'door_table_in_workers', lambda romfs, work: calls.append(1) or {})
    work = tmp_path / 'w3'
    work.mkdir()
    field.hand_over_doors(str(tmp_path / 'romfs'), str(work), log=lambda *a: None)      # another table of models: another key
    assert len(calls) == 3


def test_the_key_changes_with_the_importers_code(monkeypatch, tmp_path):
    _romfs(tmp_path)
    a = import_cache.key('door-table', import_cache.door_table_digest(), import_cache.romfs_identity(str(tmp_path / 'romfs')))
    monkeypatch.setattr(import_cache, 'door_table_digest', lambda: 'another code')
    b = import_cache.key('door-table', import_cache.door_table_digest(), import_cache.romfs_identity(str(tmp_path / 'romfs')))
    assert a != b


def _fake_block(out, whole):
    """What the released importer and its rewrites leave in `out`: files of the released maps, the manifest's released entries."""
    for n, data in (('pallet_0.glb', b'P0'), ('pallet_height.json', b'{"a":1}'), ('route1_0.glb', b'R0')):
        with open(os.path.join(out, n), 'wb') as f:
            f.write(data)
    import json
    path = os.path.join(out, 'scenery.json')
    manifest = {} if whole else json.load(open(path, encoding='utf-8'))
    manifest['pallet'] = dict(scenes=[dict(path='letsgo/pallet_0.glb', sha256='aa')])
    manifest['route1'] = dict(scenes=[dict(path='letsgo/route1_0.glb', sha256='bb')])
    json.dump(manifest, open(path, 'w', encoding='utf-8'), indent=1)


def _folder(path):
    return {n: open(os.path.join(path, n), 'rb').read() for n in sorted(os.listdir(path))}


@pytest.mark.parametrize('named', [True, False])
def test_the_released_maps_restored_from_the_cache_equal_the_ones_made_byte_for_byte(monkeypatch, tmp_path, named):
    import json
    monkeypatch.setattr(field, 'MAPS', dict(pallet=dict(released=True), route1=dict(released=True), other={}))
    cache = str(tmp_path / 'cache')
    os.makedirs(cache)

    def fresh(name):
        d = tmp_path / name
        d.mkdir()
        if named:      # an update: the folder holds a copy of the game's files, with an entry of a map this run does not make
            (d / 'celadon_0.glb').write_bytes(b'C0')
            json.dump({'pallet': dict(old=1), 'celadon': dict(scenes=[dict(path='letsgo/celadon_0.glb', sha256='cc')])}, open(d / 'scenery.json', 'w', encoding='utf-8'), indent=1)
        return str(d)
    made = fresh('made')
    before = field.released_cache_snapshot(made)
    held = json.load(open(os.path.join(made, 'scenery.json'), encoding='utf-8')) if named else {}
    _fake_block(made, whole=not named)
    if held:      # as main does after the released importer in an update
        json.dump(field.keep_entries(held, json.load(open(os.path.join(made, 'scenery.json'), encoding='utf-8'))), open(os.path.join(made, 'scenery.json'), 'w', encoding='utf-8'), indent=1)
    field.released_cache_store(cache, 'k1', made, before, named)
    restored = fresh('restored')
    assert field.released_cache_restore(cache, 'k1', restored, named) is True
    assert _folder(restored) == _folder(made)
    other = fresh('other')
    assert field.released_cache_restore(cache, 'another key', other, named) is False      # a changed key finds nothing: it recomputes
    assert 'pallet_0.glb' not in os.listdir(other)


def test_the_released_key_changes_with_code_game_files_world_and_mode(monkeypatch, tmp_path):
    monkeypatch.setattr(field, 'MAPS', dict(pallet=dict(released=True)))
    romfs = _romfs(tmp_path)
    base = field.released_cache_key(romfs, True)
    assert field.released_cache_key(romfs, False) != base
    _romfs(tmp_path, data=b'z' * 3)
    assert field.released_cache_key(romfs, True) != base
    assert field.released_cache_key(romfs, True) != base
    same = field.released_cache_key(romfs, True)
    assert field.released_cache_key(romfs, True) == same      # nothing changed: the same key
    monkeypatch.setattr(import_cache, 'released_digest', lambda: 'other code')
    assert field.released_cache_key(romfs, True) != same


def _manifest(tmp_path, names):
    import hashlib
    import json
    assets = tmp_path / 'assets'
    (assets / 'letsgo').mkdir(parents=True, exist_ok=True)
    entries = {}
    for i, n in enumerate(names):
        (assets / 'letsgo' / n).write_bytes(b'bytes of ' + n.encode() + bytes([i]))
        entries[n] = dict(scenes=[dict(path='letsgo/' + n, sha256='stale')])
    json.dump(entries, open(assets / 'letsgo' / 'scenery.json', 'w', encoding='utf-8'), indent=1)
    return str(assets / 'letsgo' / 'scenery.json'), str(assets), hashlib


def test_a_rehash_with_a_memory_reads_only_the_files_that_changed_and_writes_the_same_manifest(tmp_path):
    import mips
    names = ['a_0.glb', 'b_0.glb', 'c_0.glb']
    path, assets, hashlib = _manifest(tmp_path, names)
    plain = tmp_path / 'plain.json'
    import shutil
    shutil.copyfile(path, plain)
    changed_plain = mips.rehash_manifest(str(plain), assets)
    mem = import_cache.HashMemory(str(tmp_path / 'cache2'))
    os.makedirs(tmp_path / 'cache2')
    reads = []
    real = mem.sha256
    mem.sha256 = lambda p: reads.append(p) or real(p)
    changed = mips.rehash_manifest(path, assets, mem)
    assert changed == changed_plain and open(path, 'rb').read() == plain.read_bytes()      # cold: as today, byte for byte
    # warm: the same files, nothing read again (the manifest already holds the hashes)
    seen = dict(mem.seen)
    mem2 = import_cache.HashMemory(str(tmp_path / 'cache2'))
    assert mem2.seen == seen
    for p in [os.path.join(assets, 'letsgo', n) for n in names]:
        before = mem2.seen[os.path.abspath(p)][2]
        assert mem2.sha256(p) == before == hashlib.sha256(open(p, 'rb').read()).hexdigest()
    assert mem2.dirty is False      # nothing was hashed again
    # one file changed (another size): its new hash is read, the others' are not
    target = os.path.join(assets, 'letsgo', 'b_0.glb')
    open(target, 'wb').write(b'changed bytes, longer')
    assert mem2.sha256(target) == hashlib.sha256(b'changed bytes, longer').hexdigest()
    assert mem2.dirty is True
    assert mem2.sha256(os.path.join(assets, 'letsgo', 'a_0.glb')) == hashlib.sha256(open(os.path.join(assets, 'letsgo', 'a_0.glb'), 'rb').read()).hexdigest()
