"""Let's Go's own files, read into plain records: the zones' names, boxes, places in the files and warps. `romfs` is the folder the
player's Let's Go files lie in."""
import glob
import os
import struct

import cave_arrival as ca
import gfpak

from . import gfbcol
from .zones import WorldError


def zone_names(romfs):
    """{fnv1a64 of a zone's name: the name} from the placement table's list of zones."""
    b = open(os.path.join(romfs, 'bin', 'field', 'param', 'placement', 'table', 'ZoneNameHashTable.tbl'), 'rb').read()
    out, o = {}, 8
    while o + 10 <= len(b):
        h, n = struct.unpack_from('<QH', b, o)
        out[h] = b[o + 10:o + 10 + n - 1].decode('latin-1')
        o += 10 + n
    return out


def locate(romfs, zone):
    """(folder, source) of a zone: `source` is {"pack": "<area>/<model>"} for a zone of an area, {"room": "<folder>/<model>"} for a room."""
    found = glob.glob(os.path.join(glob.escape(romfs), 'bin', 'field', 'model', '*', zone + '_00_zone.gfbcol'))
    if len(found) != 1:
        raise WorldError('%s: %d zone boxes in the files' % (zone, len(found)))
    folder, model = os.path.basename(os.path.dirname(found[0])), zone + '_00'
    pack = os.path.exists(os.path.join(romfs, 'bin', 'archive', 'field', folder, model + '.gfpak'))
    return folder, {('pack' if pack else 'room'): folder + '/' + model}


def box(romfs, zone, folder):
    """(x0, z0, x1, z1) in units: the ground outline of the zone's box."""
    path = os.path.join(romfs, 'bin', 'field', 'model', folder, zone + '_00_zone.gfbcol')
    meshes = gfbcol.load(open(path, 'rb').read())
    if not meshes:
        raise WorldError('%s: its zone box does not read' % zone)
    xs = [float(v) for _, t in meshes for v in t[:, :, 0].ravel()]
    zs = [float(v) for _, t in meshes for v in t[:, :, 2].ravel()]
    return min(xs), min(zs), max(xs), max(zs)


def records(romfs):
    """(zone name, its bytes, its record {list number: offset}) for every zone of the placement file."""
    names = zone_names(romfs)
    for _, b in gfpak.read(os.path.join(romfs, 'bin', 'archive', 'field', 'placement.gfpak')):
        try:
            zones = ca._vec(b, ca._tab(b, ca._u32(b, 0))[0])
        except (KeyError, struct.error, IndexError):
            continue                                        # the pack holds other files too
        for z in zones:
            try:
                record = ca._tab(b, z)
                name = names[ca._q(b, ca._tab(b, ca._ref(b, record[0])), 1)]
            except (KeyError, struct.error, IndexError):
                continue
            yield name, b, record


def _child(b, t, k):
    return ca._tab(b, ca._ref(b, t[k]))


def transform(b, t):
    """A row's place: dict(at=(x, y, z), yaw=degrees, scale=(x, y, z)); a field the file leaves out is 0."""
    return dict(at=(ca._f(b, t, 0), ca._f(b, t, 1), ca._f(b, t, 2)), yaw=ca._f(b, t, 4),
                scale=(ca._f(b, t, 6), ca._f(b, t, 7), ca._f(b, t, 8)))


def warps(romfs, lists=None):
    """{zone: [dict(at=(x, z), size=(x, z), yaw, to, arrive=(x, z), face)]}: each zone's warps (placement list 4) in the file's order,
    units of the zone's own area frame; `to` is None for a destination no table names."""
    names = zone_names(romfs)
    out = {}
    for name, b, record in (lists if lists is not None else records(romfs)):
        rows = out.setdefault(name, [])
        for row in (ca._vec(b, record[4]) if 4 in record else []):
            w = _child(b, ca._tab(b, row), 0)
            here = transform(b, _child(b, w, 0))
            shape = _child(b, w, 7) if 7 in w else {}
            rows.append(dict(at=(here['at'][0], here['at'][2]), yaw=here['yaw'] + ca._f(b, shape, 4), size=(ca._f(b, shape, 6), ca._f(b, shape, 8)),
                             to=names.get(ca._q(b, w, 1)), arrive=(ca._f(b, w, 2), ca._f(b, w, 4)), face=ca._f(b, w, 5)))
    return out
