"""A mesh whose first picture repeats across is read with V turned (TRI ATTACK's rings were thick and flat; the real game draws them
thin). A reading from 34 faded-edge meshes of the moves: 16 of 16 with a repeating first picture fit only turned, 14 of 14 with a clamped
one only as they are. Needs FIRERED_LETSGO_ROMFS; skipped without it. Run: python -m pytest tools/letsgo/test_move_mesh_v.py"""
import math
import os
import struct

import pytest

import lg_particle
from moves import lg_particles

ROMFS = os.environ.get('FIRERED_LETSGO_ROMFS', '')
PARTICLE = os.path.join(ROMFS, 'bin', 'battle', 'waza', 'particle')
needs_files = pytest.mark.skipif(not (ROMFS and os.path.isdir(PARTICLE)), reason="needs the player's Let's Go files")


def mesh(move, name, emitter):
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        return next(e['mesh'] for e in lg_particles.read(f.read()) if e['name'] == emitter and 'mesh' in e)


def rows_by_radius(m):
    """(V at the innermost points, V at the outermost) of a flat ring."""
    far = [math.hypot(p[0], p[1]) for p in m['pos']]
    return tuple(sum(uv[1] for r, uv in zip(far, m['uv']) if abs(r - edge) < 0.5) / sum(abs(r - edge) < 0.5 for r in far)
                 for edge in (min(far), max(far)))


@needs_files
def test_tri_attack_s_ring_is_thin_and_outer():
    inner, outer = rows_by_radius(mesh('ew161', 'ew161_fire_tail', 'ring'))
    assert inner < 0.1 and outer > 0.9, (inner, outer)      # its picture is opaque below 0.6 of V


def as_filed(move, name, emitter):
    """The same mesh's picture places as the file holds them."""
    with open(os.path.join(PARTICLE, move, name + '.ptcl'), 'rb') as f:
        data = f.read()
    flat = lg_particle.flatten(lg_particle.walk(data, 0x40))
    for es in (s for s in flat if s['tag'] == 'ESET'):
        for e in (k for k in flat if k['tag'] == 'EMTR' and es['at'] < k['at'] < es['at'] + es['size']):
            if lg_particle.cstr(data, e['data'] + 0x10) == emitter:
                number = struct.unpack_from('<Q', data, e['data'] + lg_particles.PRIMITIVE)[0]
                return lg_particles._meshes(data, flat)[number]['uv']


@needs_files
def test_a_repeating_picture_s_mesh_is_turned():
    of = ('ew014', 'ew014_up', 'ring_under_wind_Copy1')
    assert mesh(*of)['uv'] == [[u, pytest.approx(1.0 - v, abs=1e-3)] for u, v in as_filed(*of)]


@needs_files
def test_a_clamped_picture_s_mesh_is_as_filed():
    of = ('ew030', 'ew030_df_hit', 'roll')
    assert mesh(*of)['uv'] == as_filed(*of)
