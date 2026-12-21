"""A derived picture is written under a temp name and renamed (os.replace), so a reader of the shared door-pictures folder never sees half
a file and a second writer of the same bytes is harmless (door-pictures-once: the parts of a run read one folder).
usage: python -m pytest tools/letsgo/test_derived_pictures_whole.py
"""
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gf2glb  # noqa: E402


class Picture:
    """A picture whose save writes half, lets a reader look, then writes the rest."""

    def __init__(self, dest, during):
        self.dest, self.during = dest, during

    def transpose(self, how):
        return self

    def save(self, fp, format=None):
        with open(fp, 'wb') as f:
            f.write(b'half')
            f.flush()
            self.during.append(open(self.dest, 'rb').read() if os.path.exists(self.dest) else None)
            f.write(b'-and-the-rest')


def test_a_reader_during_a_write_sees_the_old_picture_or_none_and_never_half():
    with tempfile.TemporaryDirectory() as d:
        dest = os.path.join(d, 'door.png')
        seen = []
        gf2glb.save_picture(Picture(dest, seen), dest)
        assert seen == [None], seen
        assert open(dest, 'rb').read() == b'half-and-the-rest'
        seen.clear()
        gf2glb.save_picture(Picture(dest, seen), dest)      # a second writer of the same bytes
        assert seen == [b'half-and-the-rest'], seen
        assert open(dest, 'rb').read() == b'half-and-the-rest'
        assert os.listdir(d) == ['door.png'], 'no temp file is left'


def test_every_derived_picture_of_gf2glb_goes_through_the_helper():
    src = open(os.path.join(HERE, 'gf2glb.py'), encoding='utf-8').read()
    assert src.count('.save(path)') == 0, 'a derived picture written straight into the folder'
    assert src.count('save_picture(') >= 6
