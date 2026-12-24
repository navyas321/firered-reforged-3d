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
