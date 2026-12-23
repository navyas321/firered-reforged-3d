"""The names of a Let's Go pack's animations, read from the pack itself (BL-3124, EB-13).

A pack's animation configs (files starting 18 00 00 00, the .gfbanmcfg) are FlatBuffers. The root's field 6 is the
clip list: one table per clip, field 0 the label the config's state machine uses (`ba10_waitA01`), field 1 its file's
name (`pm0092_00_ba10_waitA01.gfbanm`). A clip is named by its file's name (clip_name). The pack's folder table holds, for every file, the FNV-1a 64 hash of that file's
name and the file's index (gfpak.name_hashes). So a clip's file is files[name_hashes[fnv1a64(file name)]]: by name,
never by position. (Until 0.7.4 the names were laid over the files in sorted order; that put GASTLY's, MUK's and
BEEDRILL's clips one place off, e.g. GASTLY's "idle" was its landing clip.)

A file the configs do not name has no name (most packs hold one: a 166- or 201-frame clip that shows every eye and
fire motion once). A name whose file is not in the pack is left out."""
import struct
import gfbanm, gfpak
from gfbmdl import T

CONFIG = b'\x18\x00\x00\x00'


def config_entries(files):
    """[(clip name, file name)] from every animation config of the pack, in the configs' own order, without repeats."""
    out, seen = [], set()
    for _, d in files:
        if d[:4] != CONFIG:
            continue
        root = T(d, struct.unpack_from('<I', d, 0)[0])
        lst = root.table(6)
        if lst is None:
            continue
        for e in lst.tables(0):
            pair = (e.string(0), e.string(1))
            if pair[0] and pair[1] and pair not in seen:
                seen.add(pair)
                out.append(pair)
    return out


def clip_name(file_name):
    """A clip's name from its file's own name, the pack's prefix taken off: pm0092_00_ba10_waitA01.gfbanm ->
    ba10_waitA01. The config's own label (field 0) is not used for this: in 4 of the 209 packs it is not the file's
    name (WEEDLE labels fi20_walk01 'i20_walk01', NIDORINA labels fi21_run01 'run01', PIDGEY and NIDORAN M give the
    whole file name with the prefix)."""
    stem = file_name[:-len('.gfbanm')] if file_name.endswith('.gfbanm') else file_name
    return stem.split('_', 2)[2] if stem.count('_') >= 2 else stem


def file_indexes(files, hashes):
    """{clip name: file index} for every config entry whose file is in the pack. A clip name the configs give two
    different files would be ambiguous: it raises (none of the 209 Pokemon packs has one)."""
    out = {}
    for _, fname in config_entries(files):
        name = clip_name(fname)
        i = hashes.get(gfpak.fnv1a64(fname))
        if i is None or i >= len(files):
            continue
        if name in out and out[name] != i:
            raise ValueError('clip %s names two files' % name)
        out[name] = i
    return out


def resolve(files, hashes):
    """{clip name: parsed animation} for the named clips that are animations with bones (`hashes` from
    gfpak.name_hashes of the same pack)."""
    out = {}
    for name, i in file_indexes(files, hashes).items():
        d = files[i][1]
        if d[:4] not in (b'\x04\x00\x00\x00', b'\x14\x00\x00\x00'):
            continue
        try:
            a = gfbanm.load(d)
        except MemoryError:
            raise
        except Exception:
            continue
        if a['frames'] > 0 and a['bones']:
            out[name] = a
    return out


def pick(clips, *patterns):
    """First clip whose name contains any of the patterns, in priority order."""
    for p in patterns:
        for n in sorted(clips):
            if p in n:
                return clips[n]
    return None
