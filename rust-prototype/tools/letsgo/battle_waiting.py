"""Let's Go's waiting cameras -> assets/letsgo/battle/waiting.json: what the battle shows between moves.

bin/battle/data_table/wait_camera.prmb is a tree of nodes (field 1: children, field 2: a value) over a list of typed values. One of its
nodes lists the records: each names a clip (bin/battle/waza/camera/wait/<stem>.gfbcam and .gfbcama) and, last, the records that may not be
played after it (itself and those that look alike: a reading). Between them a record says whom the clip is by (0 the arena), the point of
that one it is told from, and a number for each size of Pokemon. The arena's clips are placed from the arena's middle; the others from
the one they are by, which the game carries to where its own battler stands."""
import json
import os
import struct

from world import flat

TABLE = ('bin', 'battle', 'data_table', 'wait_camera.prmb')
CLIPS = ('bin', 'battle', 'waza', 'camera', 'wait')
SUBJECT, ANCHOR, SIZES = 4, 5, 6         # a record's parts


def records(b):
    """[(clip stem, [indices of the records that may not follow], subject, anchor, [size numbers])], in the table's order."""
    root = flat.table(b, flat.u32(b, 0))
    nodes, values = flat.vector(b, root[0]), flat.vector(b, root[1])

    def node(i):
        return flat.table(b, nodes[i])

    def kids(i):
        t = node(i)
        if 1 not in t:
            return []
        r = flat.ref(b, t[1])
        return [flat.u32(b, r + 4 + 4 * k) for k in range(flat.u32(b, r))]

    def value(i):
        """(its kind, where it lies) of leaf node i, or None."""
        t = node(i)
        if 2 not in t or flat.u32(b, t[2]) == 0xffffffff:
            return None
        v = flat.table(b, values[flat.u32(b, t[2])])
        kind = b[v[0]] if 0 in v else 0
        held = flat.table(b, flat.ref(b, v[1])) if 1 in v else {}
        return kind, held.get(0)

    def text(i):
        held = value(i)
        if not held or held[0] != 3 or held[1] is None:
            return None
        at = flat.ref(b, held[1])
        return b[at + 4:at + 4 + flat.u32(b, at)].decode('latin-1')

    def number(i):
        """The whole number or (kind 2) the number at leaf node i; 0 where it holds none."""
        held = value(i)
        if not held or held[1] is None:
            return 0
        return round(struct.unpack_from('<f', b, held[1])[0], 4) if held[0] == 2 else struct.unpack_from('<i', b, held[1])[0]

    def clip(i):
        """The stem of the clip record i names, or None for a node that is no record."""
        inside = kids(i)
        name = text(inside[0]) if inside else None
        return name.rsplit('/', 1)[-1][:-len('.gfbcam')] if name and name.endswith('.gfbcam') else None

    for top in kids(0):
        listed = kids(top)
        if listed and all(clip(r) for r in listed):
            out = []
            for r in listed:
                after = []
                for n in kids(kids(r)[-1]):
                    held = value(n)
                    at = 0 if held is None or held[1] is None else struct.unpack_from('<i', b, held[1])[0]
                    if held is not None and at >= 0:
                        after.append(at)
                parts = kids(r)
                out.append((clip(r), after, int(number(parts[SUBJECT])), int(number(parts[ANCHOR])), [float(number(n)) for n in kids(parts[SIZES])]))
            return out
    raise ValueError('wait_camera.prmb: no list of records')


def table(recs, camera):
    """What the game reads: the clips by name, each with its frames as `camera(stem)` reads them, whom it is by and what may not follow it."""
    clips = []
    for stem, after, subject, anchor, sizes in sorted(recs):
        c = camera(stem)
        clips.append(dict(name=stem, avoid=sorted({recs[i][0] for i in after if i < len(recs)}), fps=c['fps'], fov=c['fov'],
                          position=c['position'], rotation=c['rotation'], subject=subject, anchor=anchor, size=sizes))
    return {'format': 1, 'clips': clips}


def write(romfs, dst_dir):
    """Writes `dst_dir`/waiting.json from the player's files; nothing where they have no such table."""
    path = os.path.join(romfs, *TABLE)
    if not os.path.isfile(path):
        return
    import import_letsgo_trade
    with open(path, 'rb') as f:
        recs = records(f.read())
    made = table(recs, lambda stem: import_letsgo_trade.camera(os.path.join(romfs, *CLIPS), stem))
    import battle_views
    made['views'] = battle_views.write(romfs, import_letsgo_trade.camera) + battle_views.from_capture(romfs, import_letsgo_trade.camera_of)
    with open(os.path.join(dst_dir, 'waiting.json'), 'w') as f:
        json.dump(made, f, separators=(',', ':'))
    print('battle: %d waiting clips, %d views' % (len(made['clips']), len(made['views'])))
