"""What a keeping of the reading and the layers holds under (read_cache.py): what those steps are made of, and nothing that only lies beside it."""
import os

import read_cache


def put(top, name, text):
    path = top / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def made(tmp_path, monkeypatch):
    """A made-up importer folder: a reader, a layer step that imports `close`, one kept reading and one kept layers' result."""
    tool, world, data = tmp_path / 'tool', tmp_path / 'world', tmp_path / 'data'
    for name, text in (('world/__init__.py', ''), ('world/read.py', 'import grid\n'), ('grid.py', ''), ('layers/lay.py', 'def f():\n    import close\n'),
                       ('layers/close.py', 'a = 1\n'), ('layers/rows/a.json', '{}')):
        put(tool, name, text)
    data.mkdir()
    (world / 'zones').mkdir(parents=True)
    (world / 'zones' / 'a.json').write_text('{}')
    monkeypatch.setattr(read_cache, 'HERE', str(tool))
    monkeypatch.setattr(read_cache.sys, 'path', [str(tool), str(tool / 'layers'), str(tool / 'world')] + read_cache.sys.path)
    kept = {}
    for what, roots in (('read', ('world/read.py',)), ('laid', ('layers/lay.py',))):
        kept[what] = str(tmp_path / 'kept' / what)
        read_cache.watch()
        os.listdir(str(tool / 'layers'))      # what an import does to every folder it looks in
        os.listdir(str(tool / 'layers' / 'rows'))
        read_cache.keep(kept[what], str(world), str(data), 'romfs', roots=roots)
    said = []

    def holds(what):
        return read_cache.take(kept[what], str(tmp_path / 'out' / what), str(data), 'romfs', say=said.append, what=what)
    return tool, holds, said


def test_a_test_file_a_helper_nothing_imports_and_an_untracked_file_change_no_key(tmp_path, monkeypatch):
    """A run of a tree with two files of its own beside the layers kept a reading that no other tree could take: 4.5 minutes again."""
    tool, holds, said = made(tmp_path, monkeypatch)
    for name in ('layers/test_unused.py', 'layers/unused_helper.py', 'world/test_unused_reader.py', 'conftest.py'):      # made-up names: Setup stages what a test names
        put(tool, name, 'anything\n')
    assert holds('read') and holds('laid'), said
    assert said == ['world: cache: read: used 1 zones, made again 0', 'world: cache: laid: used 1 zones, made again 0']


def test_a_change_of_a_layer_module_makes_the_layers_again_and_not_the_reading(tmp_path, monkeypatch):
    tool, holds, said = made(tmp_path, monkeypatch)
    (tool / 'layers' / 'close.py').write_text('a = 2\n')
    assert holds('read'), said
    assert not holds('laid')
    said.clear()
    read_cache.keep(str(tmp_path / 'kept' / 'laid'), str(tmp_path / 'world'), str(tmp_path / 'data'), 'romfs', roots=('layers/lay.py',), say=said.append, what='laid')
    assert said == ['world: cache: laid: used 0 zones, made again 1 zones: layers/close.py changed']


def test_a_changed_reader_or_a_new_row_of_data_is_seen(tmp_path, monkeypatch):
    tool, holds, said = made(tmp_path, monkeypatch)
    put(tool, 'layers/rows/b.json', '{}')
    assert not holds('laid')
    (tool / 'grid.py').write_text('b = 1\n')
    assert not holds('read')


def test_the_reading_is_made_of_no_layer_and_not_of_the_maker():
    """The reading placed a furniture's points by a helper in the maker, and so hung on the maker's every module and on the layers under it."""
    theirs = {os.path.relpath(p, read_cache.HERE).replace(os.sep, '/') for p in read_cache._closure(read_cache.READ, read_cache.PLACERS)}
    assert 'world/read.py' in theirs
    assert not [p for p in theirs if p.startswith(('layers/', 'moves/')) or p in ('world/make_zone.py', 'world/made_furniture.py', 'world/made_ground.py')], sorted(theirs)


def test_layers_laid_for_some_places_are_taken_for_those_alone(tmp_path, monkeypatch):
    """A run of named places lays theirs: the next run of other places must not take them for its own."""
    tool, holds, said = made(tmp_path, monkeypatch)
    kept = str(tmp_path / 'kept' / 'laid')
    read_cache.watch()
    read_cache.keep(kept, str(tmp_path / 'world'), str(tmp_path / 'data'), 'romfs', roots=('layers/lay.py',), places=['a', 'b'])
    take = lambda places: read_cache.take(kept, str(tmp_path / 'again'), str(tmp_path / 'data'), 'romfs', say=said.append, what='laid', places=places)
    assert take(['a'])
    assert not take(['a', 'c']) and not take(None)
