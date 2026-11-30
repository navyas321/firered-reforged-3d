"""The people's import finds a row's clips by the pack config's own names (BL-3124): named_clips and clips_for on
made-up packs, and over the real packs (your own Let's Go files, FIRERED_LETSGO_ROMFS; skipped without them) that every
row's clip exists and that the names point at the same files the rows were written against.
Run: python -m pytest tools/letsgo/test_people_clips.py (or run the file)."""
import json, os, struct, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gfpak, gfbanm, anim_names
import import_letsgo_trainers as people
from test_clip_names import config, pack

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')


def anim(frames, bone='Origin'):
    """A minimal animation file (04 00 00 00): `frames` frames at 30 fps, one bone with no tracks."""
    b = bytearray(struct.pack('<I', 4))
    def table(fields, values):
        """A table at the end of b whose vtable follows it; fields: list of field numbers; returns (pos, slot offsets)."""
        pos = len(b)
        b.extend(bytes(4 + 4 * len(fields)))
        vt = len(b)
        n = max(fields) + 1
        offs = [0] * n
        for k, f in enumerate(fields):
            offs[f] = 4 + 4 * k
        b.extend(struct.pack('<HH', 4 + 2 * n, 4 + 4 * len(fields)) + struct.pack('<%dH' % n, *offs))
        while len(b) % 4:
            b.append(0)
        struct.pack_into('<i', b, pos, pos - vt)
        for k, v in enumerate(values):
            if v is not None:
                struct.pack_into('<I', b, pos + 4 + 4 * k, v)
        return pos
    root = table([0, 1], [None, None])
    info = table([1, 2], [frames, 30])
    struct.pack_into('<I', b, root + 4, info - (root + 4))
    bl = table([0], [None])
    struct.pack_into('<I', b, root + 8, bl - (root + 8))
    vec = len(b)
    b.extend(struct.pack('<I', 1) + bytes(4))
    struct.pack_into('<I', b, bl + 4, vec - (bl + 4))
    bt = table([0], [None])
    struct.pack_into('<I', b, vec + 4, bt - (vec + 4))
    s = len(b)
    b.extend(struct.pack('<I', len(bone)) + bone.encode() + b'\x00')
    while len(b) % 4:
        b.append(0)
    struct.pack_into('<I', b, bt + 4, s - (bt + 4))
    return bytes(b)


def test_made_up_anim_reads():
    a = gfbanm.load(anim(41))
    assert a['frames'] == 41 and list(a['bones']) == ['Origin']


def test_a_rows_clip_is_found_by_its_files_name():
    # Stored with the sleeping clip first and the wait last: no sorted order puts the names on these files.
    path = pack([(anim(121), 'tr9999_00_ev9999_sleep01_loop.gfbanm'),
                 (config([('fi0001_wait01_loop', 'tr9999_00_fi0001_wait01_loop.gfbanm'),
                          ('ev9999_sleep01_loop', 'tr9999_00_ev9999_sleep01_loop.gfbanm'),
                          ('fi0010_walk01_loop', 'tr9999_00_fi0010_walk01_loop.gfbanm')]), None),
                 (anim(61), 'tr9999_00_fi0010_walk01_loop.gfbanm'),
                 (anim(81), 'tr9999_00_fi0001_wait01_loop.gfbanm')])
    named = people.named_clips(path)
    assert {k: v['frames'] for k, v in named.items()} == {'ev9999_sleep01_loop': 121, 'fi0010_walk01_loop': 61, 'fi0001_wait01_loop': 81}
    c = people.clips_for(path, {'pack': 'tr9999_00_x', 'clip': 'ev9999_sleep01_loop'})
    assert c['Idle']['frames'] == 121 and c['Walk']['frames'] == 61 and c['Run'] is None
    c = people.clips_for(path, {'pack': 'tr9999_00_x'}, by_name=True)
    assert c['Idle']['frames'] == 81


def test_a_second_look_moves_with_its_first_looks_clips():
    first = pack([(config([('fi0001_wait01_loop', 'tr9998_00_fi0001_wait01_loop.gfbanm')]), None),
                  (anim(77), 'tr9998_00_fi0001_wait01_loop.gfbanm')])
    d = os.path.dirname(first)
    os.replace(first, os.path.join(d, 'tr9998_00_y.gfpak'))
    second = pack([(b'\x20\x00\x00\x00model', None)])
    os.replace(second, os.path.join(d, 'tr9998_02_y.gfpak'))
    named = people.named_clips(os.path.join(d, 'tr9998_02_y.gfpak'))
    assert {k: v['frames'] for k, v in named.items()} == {'fi0001_wait01_loop': 77}


def test_real_rows_clips_exist_and_stay_on_their_files():
    if not ROMFS:
        return
    table = json.load(open(people.TABLE, encoding='utf8'))
    for key, row in table['kinds'].items():
        if not row.get('pack') or row['pack'].startswith('ob'):
            continue
        src = os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', 'tr', row['pack'] + '.gfpak')
        named = people.named_clips(src)
        if row.get('clip'):
            assert row['clip'] in named, (key, row['clip'])
    # The one row with its own clip, the old man lying down: the file its author saw (file 0, 121 frames).
    src = os.path.join(ROMFS, 'bin', 'archive', 'chara', 'data', 'tr', 'tr0064_00_oldm.gfpak')
    idx = anim_names.file_indexes(gfpak.read(src), gfpak.name_hashes(src))
    assert idx['ev9999_sleep01_loop'] == 0


if __name__ == '__main__':
    for k, v in list(globals().items()):
        if k.startswith('test_'):
            v()
            print('ok', k)
