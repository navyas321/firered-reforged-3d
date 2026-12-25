"""What a kept reading holds under (read_cache.py): what the reading is made of, and nothing that only lies beside it. One keeping for each key."""
import os

import read_cache


def put(top, name, text):
    path = top / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def tree(tmp_path, name, source='a = 1\n'):
    """A made-up importer folder, as one seat's tree has it: a reader that imports `source` and reads a row."""
    top = tmp_path / name
    for file, text in (('world/__init__.py', ''), ('world/read.py', 'from . import source\n'), ('world/source.py', source),
                       ('world/made_effects.py', 'b = 1\n'), ('rows/a.json', '{}')):
        put(top, file, text)
    return top


def seat(tmp_path, monkeypatch):
    """(keep, take, what was said) over one keeping folder for every tree, each run in the tree asked."""
    data, world, kept, said = tmp_path / 'data', tmp_path / 'world', str(tmp_path / 'kept'), []
    data.mkdir()
    (world / 'zones').mkdir(parents=True)
    paths = list(read_cache.sys.path)

    def at(top):
        monkeypatch.setattr(read_cache, 'HERE', str(top))
        monkeypatch.setattr(read_cache.sys, 'path', [str(top), str(top / 'world')] + paths)

    def keep(top, zones='{}'):
        at(top)
        (world / 'zones' / 'a.json').write_text(zones)
        read_cache.watch()
        os.listdir(str(top / 'rows'))
        read_cache.keep(kept, str(world), str(data), 'romfs', say=said.append)

    def take(top):
        at(top)
        out = tmp_path / 'out'
        if not read_cache.take(kept, str(out), str(data), 'romfs', say=said.append):
            return None
        return (out / 'zones' / 'a.json').read_text()
    return keep, take, said


def test_two_trees_with_readings_of_their_own_in_turn_both_find_theirs(tmp_path, monkeypatch):
    """One keeping for all seats: each seat's run threw out the last one's."""
    one, two = tree(tmp_path, 'one'), tree(tmp_path, 'two', 'a = 2\n')
    keep, take, said = seat(tmp_path, monkeypatch)
    keep(one, '"one"')
    assert take(two) is None
    keep(two, '"two"')
    assert said[-1] == 'world: cache: the reading: used 0 zones, made again 1 zones: world/source.py changed'
    assert (take(one), take(two), take(one)) == ('"one"', '"two"', '"one"'), said
    assert said[-1] == 'world: cache: the reading: used 1 zones, made again 0'


def test_the_newest_three_keepings_stand(tmp_path, monkeypatch):
    trees = [tree(tmp_path, 't%d' % n, 'a = %d\n' % n) for n in range(4)]
    keep, take, _ = seat(tmp_path, monkeypatch)
    for n, top in enumerate(trees):
        keep(top, str(n))
        os.utime(os.path.join(read_cache._keepings(str(tmp_path / 'kept'))[0], 'manifest.json'), (n, n))
    keep(trees[3], '3')
    assert len(os.listdir(tmp_path / 'kept')) == 3 and take(trees[0]) is None and take(trees[1]) == '1'


def test_a_source_the_reading_asks_reads_again_and_a_file_beside_it_does_not(tmp_path, monkeypatch):
    top = tree(tmp_path, 'one')
    keep, take, _ = seat(tmp_path, monkeypatch)
    keep(top)
    for name in ('world/made_effects.py', 'world/test_unused_reader.py', 'world/unused_helper.py'):      # made-up names: Setup stages what a test names
        put(top, name, 'anything\n')
    assert take(top) == '{}'
    put(top, 'world/source.py', 'a = 3\n')
    assert take(top) is None


def test_a_row_the_reading_listed_and_another_form_of_keeping_are_seen(tmp_path, monkeypatch):
    top = tree(tmp_path, 'one')
    keep, take, _ = seat(tmp_path, monkeypatch)
    keep(top)
    put(top, 'rows/b.json', '{}')
    assert take(top) is None
    keep(top)
    monkeypatch.setattr(read_cache, 'FORM', read_cache.FORM + 1)
    assert take(top) is None


def test_the_reading_is_made_of_no_maker_no_layer_and_not_of_the_cache():
    """Changes to made_effects.py outside what the reading asks, and to the cache's own file, threw the reading out."""
    theirs = {os.path.relpath(p, read_cache.HERE).replace(os.sep, '/') for p in read_cache._closure(read_cache.READ)}
    assert {'world/read.py', 'world/placing.py', 'world/source.py'} <= theirs
    assert not [p for p in theirs if p.startswith(('layers/', 'moves/', 'world/made_')) or p in ('read_cache.py', 'import_letsgo_world.py', 'world/make_zone.py')], sorted(theirs)
