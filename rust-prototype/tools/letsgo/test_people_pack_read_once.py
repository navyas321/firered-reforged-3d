"""A person's pack is read from disk ONCE (letsgo-steps-speed: the battle clips, the clips and the conversion each read it, and each second
look of a person resolved its first look's names again). A made-up pack: the read, the names and the conversion are recorders.
usage: python -m pytest tools/letsgo/test_people_pack_read_once.py
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import anim_names  # noqa: E402
import char2glb  # noqa: E402
import gfpak  # noqa: E402
import import_letsgo_trainers as tr  # noqa: E402


class Info(dict):
    def __missing__(self, key):
        return 0


def run_person(romfs, models, pack, row, base_exists=False):
    reads, resolved, converts = [], [], []
    real = (gfpak.read, gfpak.name_hashes, anim_names.resolve, char2glb.convert)
    files = [('a', b'x')]
    gfpak.read = lambda path: reads.append(path) or files
    gfpak.name_hashes = lambda path: {}
    anim_names.resolve = lambda f, h: resolved.append(f) or ({'fi0001_wait01': 'idle'} if f is files else {})

    def convert(src, out, files=None, **kw):
        converts.append(files)
        open(out, 'wb').write(b'glb')
        return Info(clips=['Idle'], height=1.0, native_speed={})
    char2glb.convert = convert
    tr._NAMED.clear()
    try:
        out = tr.make_person((romfs, models, 'k', dict(row, pack=pack), None, {'key': 'player'}, False))
    finally:
        gfpak.read, gfpak.name_hashes, anim_names.resolve, char2glb.convert = real
    return out, reads, resolved, converts, files


def test_a_persons_pack_is_read_once_and_the_clips_and_the_model_get_those_files():
    with tempfile.TemporaryDirectory() as romfs, tempfile.TemporaryDirectory() as models:
        out, reads, resolved, converts, files = run_person(romfs, models, 'tr0001_00_test', dict(clip='fi0001_wait01'))
        assert len(reads) == 1, reads                      # today: battle_clips, clips_for and the conversion each read it
        assert converts and all(c is files for c in converts), converts
        assert len(resolved) == 1, 'the names of one pack are resolved once for the battle clips and the clips'


def test_a_second_looks_first_look_is_resolved_once_for_all_second_looks():
    with tempfile.TemporaryDirectory() as folder:
        for n in ('tr0031_00_karate.gfpak', 'tr0031_01_karate.gfpak', 'tr0031_02_karate.gfpak'):
            open(os.path.join(folder, n), 'wb').write(b'')
        real = (gfpak.read, gfpak.name_hashes, anim_names.resolve)
        reads = []
        gfpak.read = lambda path: reads.append(os.path.basename(path)) or [('a', b'x')]
        gfpak.name_hashes = lambda path: {}
        anim_names.resolve = lambda f, h: {'fi0001_wait01': 'idle'} if reads[-1].startswith('tr0031_00') else {}
        tr._NAMED.clear()
        try:
            for look in ('tr0031_01_karate', 'tr0031_02_karate'):
                assert tr.named_clips(os.path.join(folder, look + '.gfpak')) == {'fi0001_wait01': 'idle'}
        finally:
            gfpak.read, gfpak.name_hashes, anim_names.resolve = real
        assert reads.count('tr0031_00_karate.gfpak') == 1, reads
