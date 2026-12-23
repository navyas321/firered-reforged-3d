"""rooms step: the search for a room's piece read every model of every building for every room and kind (`cache` is emptied per room), to find in most of them no
part of the kind by name. A process notes each model's part names as it reads it and does not read it again for a kind none of them can be."""
import gfbmdl
import import_letsgo_rooms as rooms


def test_a_model_with_no_part_of_the_kind_is_not_read_again(tmp_path, monkeypatch):
    folder = tmp_path / 'bin' / 'field' / 'model' / 't001r01'
    folder.mkdir(parents=True)
    (folder / 't001r0101_00.gfbmdl').write_bytes(b'x')
    reads = []

    def load(data):
        reads.append(1)
        return dict(bones=[dict(name='t001r01', parent=-1), dict(name='bm_chair02', parent=0)], meshes=[], groups=[], materials=[])
    monkeypatch.setattr(gfbmdl, 'load', load)
    romfs, key = str(tmp_path), 't001r01/t001r0101_00'
    assert rooms.may_hold(romfs, key, ['statue'], []), 'never read: it is read'
    rooms.Model(romfs, key)
    assert len(reads) == 1
    for words, names, may in ((['statue'], [], False), (['statue', 'chair'], [], True), (['statue'], ['bm_chair02'], True)):
        assert rooms.may_hold(romfs, key, words, names) is may, (words, names)
    assert len(reads) == 1, 'asking reads nothing'
    src = open(rooms.__file__, encoding='utf-8').read()
    assert src.count('if not may_hold(romfs, key, words, ') == 2, "both of the search's loops over every building's models ask first"
