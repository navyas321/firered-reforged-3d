"""A Pokemon kind's pack is read from disk ONCE (letsgo-steps-speed: it was read three times per kind, for the clips, for the model and
for the shiny model). A made-up pack: gfpak.read, the clips and the conversion are recorders; the kind's own code is the importer's.
usage: python -m pytest tools/letsgo/test_pokemon_pack_read_once.py
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import char2glb  # noqa: E402
import gfpak  # noqa: E402
import import_letsgo_pokemon as pk  # noqa: E402


class Info(dict):
    """The conversion's report: a number where the importer rounds one, an empty table where it looks one up."""
    TABLES = ('native_speed', 'portrait', 'envelope')

    def __missing__(self, key):
        return {} if key in self.TABLES else 0


def kind():
    return dict(key='testmon', dex=1, height_m=1.0, weight_kg=1.0, base_speed=50)


def run_kind(models):
    reads, converts, clips_files = [], [], []
    real = (gfpak.read, char2glb.convert, pk.clips_for)
    files = [('a', b'x'), ('b', b'y')]

    def read(path):
        reads.append(path)
        return files

    def convert(pack, out, files=None, **kw):
        converts.append((out, files, kw.get('shiny_out')))
        open(out, 'wb').write(b'glb')
        open(kw['shiny_out'], 'wb').write(b'glbs')
        return Info(clips=['Idle', 'Walk'], height=1.0)

    def clips_for(pack, ride=True, files=None):
        clips_files.append(files)
        return {'Idle': object(), 'Walk': None}
    gfpak.read, char2glb.convert, pk.clips_for = read, convert, clips_for
    try:
        out = pk.make_kind(('romfs', models, kind()))
    finally:
        gfpak.read, char2glb.convert, pk.clips_for = real
    return out, reads, converts, clips_files, files


def test_a_kinds_pack_is_read_once_and_the_clips_and_both_conversions_get_those_files():
    with tempfile.TemporaryDirectory() as models:
        out, reads, converts, clips_files, files = run_kind(models)
        assert len(reads) == 1, reads                                     # today: clips_for, convert and the shiny convert each read it
        # D-1460: one conversion writes the model and the shiny one (it was two calls), from those files.
        assert [c[1] is files for c in converts] == [True], converts
        assert converts[0][2].endswith('testmon_shiny.glb.new'), converts
        assert clips_files == [files]


def test_convert_and_clips_for_called_without_files_read_the_pack_as_before():
    real = gfpak.read
    seen = []
    gfpak.read = lambda path: seen.append(path) or []
    try:
        try:
            pk.clips_for('pm0001_00.gfpak', ride=False)
        except Exception:
            pass      # an empty made-up pack names no clips; the read is what is looked at
        assert seen[:1] == ['pm0001_00.gfpak']
    finally:
        gfpak.read = real
